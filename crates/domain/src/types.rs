use crate::DomainError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MasterId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OrderId(pub Uuid);

/// Максимальная допустимая сумма — 10 млрд ₽ в копейках (защита от переполнения i64).
pub const MAX_MONEY_KOPEKS: i64 = 1_000_000_000_000;

/// Денежная сумма строго в целых копейках (без плавающей точки).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct MoneyKopeks(i64);

impl MoneyKopeks {
    pub fn new(kopeks: i64) -> Result<Self, DomainError> {
        if kopeks < 0 {
            return Err(DomainError::Validation(
                "Сумма не может быть отрицательной".into(),
            ));
        }
        if kopeks > MAX_MONEY_KOPEKS {
            return Err(DomainError::Validation(
                "Сумма превышает допустимый предел".into(),
            ));
        }
        Ok(Self(kopeks))
    }

    pub fn as_i64(self) -> i64 {
        self.0
    }
}

impl TryFrom<i64> for MoneyKopeks {
    type Error = DomainError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<MoneyKopeks> for i64 {
    fn from(value: MoneyKopeks) -> Self {
        value.0
    }
}

/// Читаемый адрес витрины мастера (/@slug).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Slug(String);

impl Slug {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let normalized = raw.trim().to_ascii_lowercase();
        if normalized.len() < 3 || normalized.len() > 48 {
            return Err(DomainError::Validation(
                "Адрес витрины должен содержать от 3 до 48 символов".into(),
            ));
        }
        let valid = normalized
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        if !valid || normalized.starts_with('-') || normalized.ends_with('-') {
            return Err(DomainError::Validation(
                "Адрес витрины допускает только латиницу, цифры, дефис и подчёркивание".into(),
            ));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Slug {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<Slug> for String {
    fn from(value: Slug) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_normalizes_and_rejects_invalid() {
        assert_eq!(Slug::parse("Anna-Ceramics").unwrap().as_str(), "anna-ceramics");
        assert!(Slug::parse("ab").is_err());
        assert!(Slug::parse("-bad").is_err());
        assert!(Slug::parse("русский").is_err());
    }

    #[test]
    fn money_kopeks_rejects_negative() {
        assert_eq!(MoneyKopeks::new(450017).unwrap().as_i64(), 450017);
        assert!(MoneyKopeks::new(-1).is_err());
        assert_eq!(MoneyKopeks::try_from(1200).unwrap().as_i64(), 1200);
        assert!(MoneyKopeks::try_from(-50).is_err());
    }
}
