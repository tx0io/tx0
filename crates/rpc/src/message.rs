use tx0_json::{Number, Value};

/// Standard error codes of JSON-RPC and the language server protocol.
pub mod codes {
    pub const PARSE_ERROR: i64 = -32_700;
    pub const INVALID_REQUEST: i64 = -32_600;
    pub const METHOD_NOT_FOUND: i64 = -32_601;
    pub const INVALID_PARAMS: i64 = -32_602;
    pub const INTERNAL_ERROR: i64 = -32_603;
    pub const SERVER_NOT_INITIALIZED: i64 = -32_002;
    pub const REQUEST_CANCELLED: i64 = -32_800;
    pub const CONTENT_MODIFIED: i64 = -32_801;
}

/// A request id: a number or a string, as the client chose it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Id {
    Number(i64),
    String(String),
}

/// The error member of a response.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl Error {
    #[must_use]
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), data: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Request {
        id: Id,
        method: String,
        params: Option<Value>,
    },
    Notification {
        method: String,
        params: Option<Value>,
    },
    /// `id` is `None` only for errors about messages whose id could not be read.
    Response {
        id: Option<Id>,
        result: Result<Value, Error>,
    },
}

impl Message {
    /// Reads a message from JSON text.
    ///
    /// # Errors
    ///
    /// With a parse error for text that is not JSON, and an invalid-request error for JSON
    /// that is not a JSON-RPC 2.0 message. Either can be sent back as the response.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let value = tx0_json::parse(text).map_err(|e| Error::new(codes::PARSE_ERROR, e.to_string()))?;
        Self::from_value(&value)
    }

    /// # Errors
    ///
    /// If the value is not a JSON-RPC 2.0 message.
    pub fn from_value(value: &Value) -> Result<Self, Error> {
        let invalid = |why: &str| Error::new(codes::INVALID_REQUEST, why);
        if value.as_object().is_none() {
            return Err(invalid("a message is a JSON object"));
        }
        if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(invalid("`jsonrpc` must be \"2.0\""));
        }
        let id = match value.get("id") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(raw) => Some(Some(read_id(raw).ok_or_else(|| invalid("an id is a string or an integer"))?)),
        };
        let params = match value.get("params") {
            None => None,
            Some(params @ (Value::Array(_) | Value::Object(_))) => Some(params.clone()),
            Some(_) => return Err(invalid("`params` is an array or an object")),
        };
        if let Some(method) = value.get("method") {
            let method = method.as_str().ok_or_else(|| invalid("`method` is a string"))?.to_owned();
            return match id {
                None => Ok(Self::Notification { method, params }),
                Some(Some(id)) => Ok(Self::Request { id, method, params }),
                Some(None) => Err(invalid("a request id is not null")),
            };
        }
        let id = id.ok_or_else(|| invalid("a response has an id"))?;
        let result = match (value.get("result"), value.get("error")) {
            (Some(result), None) => Ok(result.clone()),
            (None, Some(error)) => Err(read_error(error).ok_or_else(|| invalid("malformed error object"))?),
            _ => return Err(invalid("a response has exactly one of `result` and `error`")),
        };
        Ok(Self::Response { id, result })
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut members = vec![("jsonrpc".to_owned(), Value::String("2.0".into()))];
        match self {
            Self::Request { id, method, params } => {
                members.push(("id".into(), id_value(Some(id))));
                members.push(("method".into(), Value::String(method.clone())));
                members.extend(params.clone().map(|p| ("params".to_owned(), p)));
            }
            Self::Notification { method, params } => {
                members.push(("method".into(), Value::String(method.clone())));
                members.extend(params.clone().map(|p| ("params".to_owned(), p)));
            }
            Self::Response { id, result } => {
                members.push(("id".into(), id_value(id.as_ref())));
                match result {
                    Ok(value) => members.push(("result".into(), value.clone())),
                    Err(error) => {
                        let mut fields = vec![
                            ("code".to_owned(), Value::Number(Number::from(error.code))),
                            ("message".to_owned(), Value::String(error.message.clone())),
                        ];
                        fields.extend(error.data.clone().map(|d| ("data".to_owned(), d)));
                        members.push(("error".into(), Value::Object(fields)));
                    }
                }
            }
        }
        Value::Object(members)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        self.to_value().to_json()
    }
}

fn read_id(value: &Value) -> Option<Id> {
    match value {
        Value::String(s) => Some(Id::String(s.clone())),
        Value::Number(_) => value.as_i64().map(Id::Number),
        _ => None,
    }
}

fn id_value(id: Option<&Id>) -> Value {
    match id {
        None => Value::Null,
        Some(Id::Number(n)) => Value::Number(Number::from(*n)),
        Some(Id::String(s)) => Value::String(s.clone()),
    }
}

fn read_error(value: &Value) -> Option<Error> {
    Some(Error {
        code: value.get("code")?.as_i64()?,
        message: value.get("message")?.as_str()?.to_owned(),
        data: value.get("data").cloned(),
    })
}
