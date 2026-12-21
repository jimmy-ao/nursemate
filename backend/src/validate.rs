//! Checks shared by request bodies.

use time::{Date, OffsetDateTime};

use crate::error::ApiError;

time::serde::format_description!(pub iso_date, Date, "[year]-[month]-[day]");

pub const SHORT: usize = 200;
pub const LONG: usize = 5_000;

/// Text that must be there.
pub fn required(value: &str, max: usize, message: &'static str) -> Result<(), ApiError> {
    check((1..=max).contains(&value.trim().chars().count()), message)
}

/// Text that may be left out.
pub fn optional(value: Option<&str>, max: usize, message: &'static str) -> Result<(), ApiError> {
    check(
        value.is_none_or(|value| value.chars().count() <= max),
        message,
    )
}

pub fn phone(value: Option<&str>) -> Result<(), ApiError> {
    check(
        value.is_none_or(is_e164),
        "Enter the phone number in international format, such as +33199000001.",
    )
}

/// Allows tomorrow's UTC date, because the nurse's own day can be ahead of UTC.
pub fn not_in_future(date: Option<Date>, message: &'static str) -> Result<(), ApiError> {
    let today = OffsetDateTime::now_utc().date();
    let latest = today.next_day().unwrap_or(today);
    check(date.is_none_or(|date| date <= latest), message)
}

pub fn check(ok: bool, message: &'static str) -> Result<(), ApiError> {
    if ok {
        Ok(())
    } else {
        Err(ApiError::Validation(message))
    }
}

fn is_e164(phone: &str) -> bool {
    phone.strip_prefix('+').is_some_and(|digits| {
        (7..=15).contains(&digits.len())
            && !digits.starts_with('0')
            && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::is_e164;

    #[test]
    fn accepts_only_international_phone_numbers() {
        assert!(is_e164("+33199000001"));
        for phone in [
            "0199000001",
            "+0199000001",
            "+331",
            "+33 1 99 00",
            "+3319900000112345",
        ] {
            assert!(!is_e164(phone), "{phone} should be rejected");
        }
    }
}
