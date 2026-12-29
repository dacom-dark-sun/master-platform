use master_platform_domain::crm::{ExportWriterPort, MasterClient};
use master_platform_domain::DomainError;
use rust_xlsxwriter::{Format, Workbook};

pub struct NativeCrmExporter;

/// Защита от CSV/Excel formula injection (OWASP): префиксуем ячейки с =, +, -, @ (в т.ч. после пробелов/переносов) или управляющими символами.
fn sanitize_spreadsheet_cell(raw: &str) -> String {
    let trimmed = raw.trim_start();
    if trimmed.starts_with(['=', '+', '-', '@']) || raw.starts_with(['\t', '\r', '\n']) {
        format!("'{raw}")
    } else {
        raw.to_string()
    }
}

fn format_rubles_plain(kopeks: i64) -> String {
    let rub = kopeks / 100;
    let k = (kopeks % 100).abs();
    format!("{rub}.{k:02}")
}

impl ExportWriterPort for NativeCrmExporter {
    fn encode_csv_header(&self) -> Result<Vec<u8>, DomainError> {
        let mut buf: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
        {
            let mut wtr = csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(&mut buf);
            wtr.write_record([
                "Имя",
                "Почта",
                "Телефон",
                "Источник (QR)",
                "Бонусный баланс",
                "Заказов",
                "Сумма (₽)",
                "Заметки",
                "Добавлен (UTC)",
            ])
            .map_err(|_| DomainError::Internal("Ошибка формирования заголовка CSV".into()))?;
            wtr.flush()
                .map_err(|_| DomainError::Internal("Ошибка финализации заголовка CSV".into()))?;
        }
        Ok(buf)
    }

    fn encode_csv_batch(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError> {
        let mut buf: Vec<u8> = Vec::new();
        {
            let mut wtr = csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(&mut buf);
            for c in rows {
                wtr.write_record([
                    sanitize_spreadsheet_cell(&c.display_name),
                    sanitize_spreadsheet_cell(c.email.as_deref().unwrap_or("")),
                    sanitize_spreadsheet_cell(c.phone.as_deref().unwrap_or("")),
                    sanitize_spreadsheet_cell(&c.source_label),
                    c.bonus_balance.to_string(),
                    c.orders_count.to_string(),
                    format_rubles_plain(c.total_spent_kopeks.as_i64()),
                    sanitize_spreadsheet_cell(&c.notes),
                    c.created_at.format("%Y-%m-%d %H:%M").to_string(),
                ])
                .map_err(|_| DomainError::Internal("Ошибка записи строки CSV".into()))?;
            }
            wtr.flush()
                .map_err(|_| DomainError::Internal("Ошибка финализации пакета CSV".into()))?;
        }
        Ok(buf)
    }

    fn encode_csv(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError> {
        let mut buf = self.encode_csv_header()?;
        buf.extend_from_slice(&self.encode_csv_batch(rows)?);
        Ok(buf)
    }

    fn encode_xlsx(&self, rows: &[MasterClient]) -> Result<Vec<u8>, DomainError> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet
            .set_name("Клиенты")
            .map_err(|_| DomainError::Internal("Ошибка создания листа XLSX".into()))?;

        let header_fmt = Format::new().set_bold();
        let headers = [
            "Имя",
            "Почта",
            "Телефон",
            "Источник (QR)",
            "Бонусный баланс",
            "Заказов",
            "Сумма (₽)",
            "Заметки",
            "Добавлен (UTC)",
        ];
        for (col, title) in headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, col as u16, *title, &header_fmt)
                .map_err(|_| DomainError::Internal("Ошибка записи заголовка XLSX".into()))?;
        }

        let map_xlsx = |_| DomainError::Internal("Ошибка записи ячейки XLSX".into());
        for (idx, c) in rows.iter().enumerate() {
            let r = (idx + 1) as u32;
            sheet
                .write_string(r, 0, sanitize_spreadsheet_cell(&c.display_name))
                .map_err(map_xlsx)?;
            sheet
                .write_string(
                    r,
                    1,
                    sanitize_spreadsheet_cell(c.email.as_deref().unwrap_or("")),
                )
                .map_err(map_xlsx)?;
            sheet
                .write_string(
                    r,
                    2,
                    sanitize_spreadsheet_cell(c.phone.as_deref().unwrap_or("")),
                )
                .map_err(map_xlsx)?;
            sheet
                .write_string(r, 3, sanitize_spreadsheet_cell(&c.source_label))
                .map_err(map_xlsx)?;
            sheet
                .write_number(r, 4, f64::from(c.bonus_balance))
                .map_err(map_xlsx)?;
            sheet
                .write_number(r, 5, f64::from(c.orders_count))
                .map_err(map_xlsx)?;
            sheet
                .write_string(r, 6, format_rubles_plain(c.total_spent_kopeks.as_i64()))
                .map_err(map_xlsx)?;
            sheet
                .write_string(r, 7, sanitize_spreadsheet_cell(&c.notes))
                .map_err(map_xlsx)?;
            sheet
                .write_string(r, 8, c.created_at.format("%Y-%m-%d %H:%M").to_string())
                .map_err(map_xlsx)?;
        }

        workbook
            .save_to_buffer()
            .map_err(|_| DomainError::Internal("Ошибка сборки файла XLSX".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use master_platform_domain::{MasterId, MoneyKopeks};
    use uuid::Uuid;

    #[test]
    fn exports_utf8_bom_csv_and_valid_xlsx_zip() {
        let now = Utc::now();
        let rows = vec![MasterClient {
            id: Uuid::now_v7(),
            master_id: MasterId(Uuid::now_v7()),
            user_id: None,
            display_name: "=SUM(A1:A2)".into(),
            email: Some("ivan@example.ru".into()),
            phone: Some("+7 999 000-00-00".into()),
            source_qr_id: None,
            source_label: "Ярмарка 18 мая".into(),
            notes: "Любит тёмную глазурь".into(),
            bonus_balance: 300,
            orders_count: 2,
            total_spent_kopeks: MoneyKopeks::new(450_000).unwrap(),
            last_order_at: Some(now),
            created_at: now,
            updated_at: now,
        }];

        let exporter = NativeCrmExporter;
        let csv_bytes = exporter.encode_csv(&rows).unwrap();
        assert!(csv_bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let text = String::from_utf8(csv_bytes[3..].to_vec()).unwrap();
        assert!(text.contains("'=SUM(A1:A2)"));
        assert!(text.contains("Ярмарка 18 мая"));

        let xlsx_bytes = exporter.encode_xlsx(&rows).unwrap();
        assert!(xlsx_bytes.starts_with(b"PK\x03\x04"));
    }
}
