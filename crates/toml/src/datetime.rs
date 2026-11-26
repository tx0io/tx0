//! Dates and times as TOML has them: the four kinds of RFC 3339 values, validated, with no
//! notion of time zones beyond a fixed offset.

use std::fmt;
use std::str::FromStr;

use crate::position::Locator;
use crate::{Error, ErrorKind};

/// A day of the proleptic Gregorian calendar between the years 0 and 9999.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// The date, if it exists.
    #[must_use]
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid =
            year <= 9999 && (1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day);
        valid.then_some(Self { year, month, day })
    }

    #[must_use]
    pub fn year(self) -> u16 {
        self.year
    }

    #[must_use]
    pub fn month(self) -> u8 {
        self.month
    }

    #[must_use]
    pub fn day(self) -> u8 {
        self.day
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A time of day with nanoseconds. The second may be 60, for a leap second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
}

impl Time {
    /// The time, if every part is in range.
    #[must_use]
    pub fn new(hour: u8, minute: u8, second: u8, nanosecond: u32) -> Option<Self> {
        let valid = hour < 24 && minute < 60 && second <= 60 && nanosecond < 1_000_000_000;
        valid.then_some(Self { hour, minute, second, nanosecond })
    }

    #[must_use]
    pub fn hour(self) -> u8 {
        self.hour
    }

    #[must_use]
    pub fn minute(self) -> u8 {
        self.minute
    }

    #[must_use]
    pub fn second(self) -> u8 {
        self.second
    }

    #[must_use]
    pub fn nanosecond(self) -> u32 {
        self.nanosecond
    }
}

/// A fixed offset from UTC, less than a day in either direction. `Z`, `+00:00` and `-00:00`
/// are all the offset zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Offset {
    minutes: i16,
}

impl Offset {
    pub const UTC: Self = Self { minutes: 0 };

    /// The offset of `minutes` east of UTC, if it is less than a day.
    #[must_use]
    pub fn from_minutes(minutes: i16) -> Option<Self> {
        (minutes.abs() < 24 * 60).then_some(Self { minutes })
    }

    #[must_use]
    pub fn minutes(self) -> i16 {
        self.minutes
    }
}

/// A date, a time or both, in the four combinations that TOML allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Datetime {
    /// A moment: `1979-05-27T07:32:00Z`.
    OffsetDatetime(Date, Time, Offset),
    /// A date and time of day, without saying where: `1979-05-27T07:32:00`.
    LocalDatetime(Date, Time),
    /// `1979-05-27`.
    LocalDate(Date),
    /// `07:32:00`.
    LocalTime(Time),
}

impl Datetime {
    #[must_use]
    pub fn date(self) -> Option<Date> {
        match self {
            Self::OffsetDatetime(date, ..) | Self::LocalDatetime(date, _) | Self::LocalDate(date) => {
                Some(date)
            }
            Self::LocalTime(_) => None,
        }
    }

    #[must_use]
    pub fn time(self) -> Option<Time> {
        match self {
            Self::OffsetDatetime(_, time, _) | Self::LocalDatetime(_, time) | Self::LocalTime(time) => {
                Some(time)
            }
            Self::LocalDate(_) => None,
        }
    }

    #[must_use]
    pub fn offset(self) -> Option<Offset> {
        match self {
            Self::OffsetDatetime(.., offset) => Some(offset),
            _ => None,
        }
    }

    pub(crate) fn type_name(self) -> &'static str {
        match self {
            Self::OffsetDatetime(..) => "offset date-time",
            Self::LocalDatetime(..) => "local date-time",
            Self::LocalDate(_) => "local date",
            Self::LocalTime(_) => "local time",
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Fractions of a second are written with as few digits as they need.
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)?;
        if self.nanosecond > 0 {
            let digits = format!("{:09}", self.nanosecond);
            write!(f, ".{}", digits.trim_end_matches('0'))?;
        }
        Ok(())
    }
}

impl fmt::Display for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.minutes == 0 {
            return f.write_str("Z");
        }
        let sign = if self.minutes < 0 { '-' } else { '+' };
        let minutes = self.minutes.unsigned_abs();
        write!(f, "{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

/// RFC 3339 with `T` between date and time.
impl fmt::Display for Datetime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OffsetDatetime(date, time, offset) => write!(f, "{date}T{time}{offset}"),
            Self::LocalDatetime(date, time) => write!(f, "{date}T{time}"),
            Self::LocalDate(date) => write!(f, "{date}"),
            Self::LocalTime(time) => write!(f, "{time}"),
        }
    }
}

/// Reads a date-time as a TOML value would be written.
impl FromStr for Datetime {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        parse(s.as_bytes()).map_err(|invalid| {
            let position = Locator::new(s.as_bytes()).locate(invalid.at);
            Error::new(ErrorKind::InvalidDatetime, Some(position), invalid.message.to_owned())
        })
    }
}

/// Why a date-time is invalid, at an offset into it.
pub(crate) struct Invalid {
    pub(crate) at: usize,
    pub(crate) message: &'static str,
}

/// Reads one date-time, which must make up all of `text`.
///
/// A time is recognised by the colon after its hour; anything else must start with a date.
/// Digits beyond nanoseconds are read and dropped, as TOML asks of implementations with less
/// precision.
pub(crate) fn parse(text: &[u8]) -> Result<Datetime, Invalid> {
    let mut reader = Reader { text, at: 0 };
    let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
    if text.get(digits) == Some(&b':') {
        let time = reader.time()?;
        return reader.end(Datetime::LocalTime(time));
    }
    let date = reader.date()?;
    match reader.peek() {
        Some(b'T' | b't' | b' ') => reader.at += 1,
        _ => return reader.end(Datetime::LocalDate(date)),
    }
    let time = reader.time()?;
    let offset = match reader.peek() {
        Some(b'Z' | b'z') => {
            reader.at += 1;
            Offset::UTC
        }
        Some(sign @ (b'+' | b'-')) => {
            reader.at += 1;
            reader.offset(sign == b'-')?
        }
        _ => return reader.end(Datetime::LocalDatetime(date, time)),
    };
    reader.end(Datetime::OffsetDatetime(date, time, offset))
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn invalid(&self, message: &'static str) -> Invalid {
        Invalid { at: self.at, message }
    }

    /// `value`, if nothing follows it.
    fn end(&self, value: Datetime) -> Result<Datetime, Invalid> {
        match (self.peek(), value) {
            (None, _) => Ok(value),
            (Some(b'Z' | b'z' | b'+' | b'-'), Datetime::LocalDate(_)) => {
                Err(self.invalid("a local date cannot have an offset"))
            }
            (Some(b'Z' | b'z' | b'+' | b'-'), Datetime::LocalTime(_)) => {
                Err(self.invalid("a local time cannot have an offset"))
            }
            (Some(_), _) => Err(self.invalid("unexpected characters after the date-time")),
        }
    }

    fn digit(&mut self, message: &'static str) -> Result<u8, Invalid> {
        match self.peek() {
            Some(digit @ b'0'..=b'9') => {
                self.at += 1;
                Ok(digit - b'0')
            }
            _ => Err(self.invalid(message)),
        }
    }

    fn two_digits(&mut self, message: &'static str) -> Result<u8, Invalid> {
        Ok(self.digit(message)? * 10 + self.digit(message)?)
    }

    fn expect(&mut self, byte: u8, message: &'static str) -> Result<(), Invalid> {
        if self.peek() != Some(byte) {
            return Err(self.invalid(message));
        }
        self.at += 1;
        Ok(())
    }

    fn date(&mut self) -> Result<Date, Invalid> {
        const FORM: &str = "expected a date of the form YYYY-MM-DD";
        let year = u16::from(self.two_digits(FORM)?) * 100 + u16::from(self.two_digits(FORM)?);
        self.expect(b'-', FORM)?;
        let month_at = self.at;
        let month = self.two_digits(FORM)?;
        self.expect(b'-', FORM)?;
        let day_at = self.at;
        let day = self.two_digits(FORM)?;
        if !(1..=12).contains(&month) {
            return Err(Invalid { at: month_at, message: "the month must be between 01 and 12" });
        }
        Date::new(year, month, day).ok_or(Invalid { at: day_at, message: "the month has no such day" })
    }

    fn time(&mut self) -> Result<Time, Invalid> {
        const FORM: &str = "expected a time of the form HH:MM:SS";
        let start = self.at;
        let hour = self.two_digits(FORM)?;
        self.expect(b':', FORM)?;
        let minute = self.two_digits(FORM)?;
        self.expect(b':', FORM)?;
        let second = self.two_digits(FORM)?;
        let mut nanosecond = 0;
        if self.peek() == Some(b'.') {
            self.at += 1;
            let digits_at = self.at;
            let mut scale = 100_000_000;
            while let Some(digit @ b'0'..=b'9') = self.peek() {
                nanosecond += u32::from(digit - b'0') * scale;
                scale /= 10;
                self.at += 1;
            }
            if self.at == digits_at {
                return Err(self.invalid("expected digits after the decimal point"));
            }
        }
        let out_of_range = |offset, message| Err(Invalid { at: start + offset, message });
        if hour > 23 {
            return out_of_range(0, "the hour must be between 00 and 23");
        }
        if minute > 59 {
            return out_of_range(3, "the minute must be between 00 and 59");
        }
        if second > 60 {
            return out_of_range(6, "the second must be between 00 and 60");
        }
        Ok(Time { hour, minute, second, nanosecond })
    }

    fn offset(&mut self, negative: bool) -> Result<Offset, Invalid> {
        const FORM: &str = "expected an offset of the form +HH:MM";
        let start = self.at;
        let hours = self.two_digits(FORM)?;
        self.expect(b':', FORM)?;
        let minutes = self.two_digits(FORM)?;
        if hours > 23 || minutes > 59 {
            return Err(Invalid { at: start, message: "the offset must be less than 24 hours" });
        }
        let minutes = i16::from(hours) * 60 + i16::from(minutes);
        Ok(Offset { minutes: if negative { -minutes } else { minutes } })
    }
}
