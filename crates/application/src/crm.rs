use master_platform_domain::crm::{
    validate_display_name, validate_notes, validate_optional_email, validate_optional_phone,
    AdjustBonusInput, BonusEntry, BonusLedgerPage, ClientMasterListPage, CreateManualClientInput,
    CrmCursor, CrmRepo, ExportFormat, ExportWriterPort, MasterClient, MasterClientPage,
    UpdateClientInput,
};
use master_platform_domain::realtime::{EventPublisherPort, RealtimePayload};
use master_platform_domain::{DomainError, MasterId, UserId};
use std::sync::Arc;
use uuid::Uuid;

pub struct CrmService {
    repo: Arc<dyn CrmRepo>,
    exporter: Arc<dyn ExportWriterPort>,
    events: Arc<dyn EventPublisherPort>,
}

impl CrmService {
    pub fn new(
        repo: Arc<dyn CrmRepo>,
        exporter: Arc<dyn ExportWriterPort>,
        events: Arc<dyn EventPublisherPort>,
    ) -> Self {
        Self {
            repo,
            exporter,
            events,
        }
    }

    pub async fn list_master_clients(
        &self,
        master_id: MasterId,
        search_raw: Option<&str>,
        source_qr_id: Option<Uuid>,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<MasterClientPage, DomainError> {
        let search = search_raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(80).collect::<String>());
        self.repo
            .list_clients(
                master_id,
                search.as_deref(),
                source_qr_id,
                cursor,
                limit.clamp(1, 50),
            )
            .await
    }

    pub async fn create_manual_client(
        &self,
        master_id: MasterId,
        display_name: &str,
        email: Option<&str>,
        phone: Option<&str>,
        source_qr_id: Option<Uuid>,
        notes: &str,
    ) -> Result<MasterClient, DomainError> {
        let input = CreateManualClientInput {
            display_name: validate_display_name(display_name)?,
            email: validate_optional_email(email)?,
            phone: validate_optional_phone(phone)?,
            source_qr_id,
            notes: validate_notes(notes)?,
        };
        self.repo.create_manual_client(master_id, &input).await
    }

    pub async fn update_client(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        display_name: &str,
        phone: Option<&str>,
        notes: &str,
    ) -> Result<MasterClient, DomainError> {
        let input = UpdateClientInput {
            display_name: validate_display_name(display_name)?,
            phone: validate_optional_phone(phone)?,
            notes: validate_notes(notes)?,
        };
        self.repo.update_client(master_id, client_id, &input).await
    }

    pub async fn list_client_bonuses(
        &self,
        master_id: MasterId,
        client_id: Uuid,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<BonusLedgerPage, DomainError> {
        if self
            .repo
            .find_client_for_master(master_id, client_id)
            .await?
            .is_none()
        {
            return Err(DomainError::Forbidden(
                "Клиент не найден или принадлежит другому мастеру".into(),
            ));
        }
        self.repo
            .list_bonus_ledger(master_id, client_id, cursor, limit.clamp(1, 50))
            .await
    }

    pub async fn adjust_bonus(
        &self,
        master_id: MasterId,
        master_user_id: UserId,
        client_id: Uuid,
        delta_points: i32,
        reason: &str,
        idempotency_key: &str,
    ) -> Result<BonusEntry, DomainError> {
        if delta_points == 0 || i64::from(delta_points).abs() > 100_000 {
            return Err(DomainError::Validation(
                "Количество баллов должно быть ненулевым и не превышать 100 000 за операцию".into(),
            ));
        }
        let clean_reason = reason.trim();
        if clean_reason.chars().count() < 2 || clean_reason.chars().count() > 200 {
            return Err(DomainError::Validation(
                "Укажите причину операции с баллами (от 2 до 200 символов)".into(),
            ));
        }
        let clean_key = idempotency_key.trim();
        if clean_key.is_empty() || clean_key.len() > 128 {
            return Err(DomainError::Validation(
                "Заголовок Idempotency-Key обязателен (до 128 символов)".into(),
            ));
        }
        // Привязываем ключ идемпотентности к master_id, исключая коллизии между мастерами.
        let scoped_key = format!("manual:{}:{}", master_id.0, clean_key);

        let (entry, linked_user_id) = self
            .repo
            .adjust_bonus_atomic(
                master_id,
                &AdjustBonusInput {
                    client_id,
                    order_id: None,
                    delta_points,
                    reason: clean_reason.to_string(),
                    idempotency_key: scoped_key,
                },
            )
            .await?;

        let payload = RealtimePayload::BonusUpdated {
            master_id: master_id.0,
            client_id,
            balance_points: entry.balance_after,
        };
        let _ = self
            .events
            .publish(master_user_id, "bonus.updated", payload.clone())
            .await;
        if let Some(uid) = linked_user_id {
            if uid != master_user_id {
                let _ = self.events.publish(uid, "bonus.updated", payload).await;
            }
        }
        Ok(entry)
    }

    pub fn csv_header_bytes(&self) -> Result<Vec<u8>, DomainError> {
        self.exporter.encode_csv_header()
    }

    pub async fn fetch_export_csv_chunk(
        &self,
        master_id: MasterId,
        cursor: Option<CrmCursor>,
        batch_size: i64,
    ) -> Result<(Vec<u8>, Option<CrmCursor>), DomainError> {
        let page = self
            .repo
            .list_clients_batch_for_export(master_id, cursor, batch_size.clamp(1, 1000))
            .await?;
        let bytes = self.exporter.encode_csv_batch(&page.items)?;
        Ok((bytes, page.next_cursor))
    }

    /// Экспорт клиентской базы мастера в XLSX батчами по курсору (без тихого усечения).
    pub async fn export_master_clients_xlsx(
        &self,
        master_id: MasterId,
    ) -> Result<Vec<u8>, DomainError> {
        let mut all_rows = Vec::new();
        let mut cursor: Option<CrmCursor> = None;
        const BATCH_SIZE: i64 = 500;
        const MAX_XLSX_ROWS: usize = 100_000;

        loop {
            let page = self
                .repo
                .list_clients_batch_for_export(master_id, cursor, BATCH_SIZE)
                .await?;
            all_rows.extend(page.items);
            if all_rows.len() > MAX_XLSX_ROWS {
                return Err(DomainError::Validation(
                    "В базе более 100 000 записей: для полной потоковой выгрузки выберите формат CSV"
                        .into(),
                ));
            }
            if page.next_cursor.is_none() {
                break;
            }
            cursor = page.next_cursor;
        }

        self.exporter.encode_xlsx(&all_rows)
    }

    pub async fn export_master_clients(
        &self,
        master_id: MasterId,
        format: ExportFormat,
    ) -> Result<(Vec<u8>, &'static str, &'static str), DomainError> {
        match format {
            ExportFormat::Csv => {
                let mut out = self.csv_header_bytes()?;
                let mut cursor: Option<CrmCursor> = None;
                loop {
                    let (chunk, next) = self.fetch_export_csv_chunk(master_id, cursor, 500).await?;
                    out.extend_from_slice(&chunk);
                    if next.is_none() {
                        break;
                    }
                    cursor = next;
                }
                Ok((out, "text/csv; charset=utf-8", "clients-export.csv"))
            }
            ExportFormat::Xlsx => Ok((
                self.export_master_clients_xlsx(master_id).await?,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                "clients-export.xlsx",
            )),
        }
    }

    pub async fn list_my_masters(
        &self,
        client_user_id: UserId,
        verified_email: Option<&str>,
        cursor: Option<CrmCursor>,
        limit: i64,
    ) -> Result<ClientMasterListPage, DomainError> {
        if cursor.is_none() {
            if let Some(email) = verified_email.map(str::trim).filter(|e| !e.is_empty()) {
                let _ = self.repo.merge_offline_by_email(client_user_id, email).await;
            }
        }
        self.repo
            .list_masters_for_client(client_user_id, cursor, limit.clamp(1, 50))
            .await
    }
}
