//! The JSON-RPC methods are fixed. The tool names behind tools/call are supplied at runtime.
use super::super::tools::{object, resources, tools};
use super::{
    Call, CallError, GENERIC_ERROR, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST,
    METHOD_NOT_FOUND, Out, PARSE_ERROR, PROTOCOL_VERSION, SETTINGS_UI, SUPPORTED_PROTOCOLS, Server,
    as_text,
};
use car_machine::json::{Map, Str, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Initialize,
    Ping,
    ToolsList,
    ResourcesList,
    ResourceTemplatesList,
    PromptsList,
    ResourcesRead,
    ToolsCall,
}

impl Method {
    pub const ALL: [Self; 8] = [
        Self::Initialize,
        Self::Ping,
        Self::ToolsList,
        Self::ResourcesList,
        Self::ResourceTemplatesList,
        Self::PromptsList,
        Self::ResourcesRead,
        Self::ToolsCall,
    ];
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.name() == name)
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Initialize => "initialize",
            Self::Ping => "ping",
            Self::ToolsList => "tools/list",
            Self::ResourcesList => "resources/list",
            Self::ResourceTemplatesList => "resources/templates/list",
            Self::PromptsList => "prompts/list",
            Self::ResourcesRead => "resources/read",
            Self::ToolsCall => "tools/call",
        }
    }
}

pub(super) fn request_id(message: &Map) -> Option<&Value> {
    message.get("id")
}

pub(super) enum Request<'a> {
    Notification,
    Invalid(&'a Value, RpcError),
    Ready {
        id: &'a Value,
        method: Method,
        params: &'a Map,
    },
}

impl<'a> Request<'a> {
    pub(super) fn read(message: &'a Map, empty: &'a Value) -> Self {
        let id = request_id(message);
        let valid = match id {
            None | Some(Value::Null | Value::Str(_) | Value::Int(_)) => true,
            Some(Value::Float(x)) => x.is_finite(),
            _ => false,
        };
        if !valid {
            return Self::Invalid(&car_machine::json::NULL, RpcError::InvalidRequest);
        }
        let invalid = || {
            Self::Invalid(
                id.unwrap_or(&car_machine::json::NULL),
                RpcError::InvalidRequest,
            )
        };
        if message.get("jsonrpc").and_then(as_text) != Some("2.0") {
            return invalid();
        }
        let Some(Value::Str(name)) = message.get("method") else {
            return invalid();
        };
        // Even an unknown method with bad params is silent without an id.
        let Some(id) = id else {
            return Self::Notification;
        };
        let Value::Object(params) = message.get("params").unwrap_or(empty) else {
            return Self::Invalid(
                id,
                RpcError::InvalidParams("params must be an object".into()),
            );
        };
        let Some(method) = name.as_str().and_then(Method::from_name) else {
            return Self::Invalid(id, RpcError::MethodNotFound(name.clone()));
        };
        Self::Ready { id, method, params }
    }
}

impl Server<'_> {
    pub(super) fn invoke(&mut self, method: Method, params: &Map, empty: &Value) -> Out<Value> {
        match method {
            Method::Initialize => {
                let version = params
                    .get("protocolVersion")
                    .and_then(as_text)
                    .filter(|v| SUPPORTED_PROTOCOLS.contains(v))
                    .unwrap_or(PROTOCOL_VERSION);
                Ok(self.initialize(version))
            }
            Method::Ping => Ok(object([])),
            Method::ToolsList => {
                let plugged = self.plugged()?;
                let mut listed = tools();
                listed.extend(plugged);
                Ok(object([("tools", Value::Array(listed))]))
            }
            Method::ResourcesList => Ok(object([("resources", Value::Array(resources()))])),
            Method::ResourceTemplatesList => {
                Ok(object([("resourceTemplates", Value::Array(Vec::new()))]))
            }
            Method::PromptsList => Ok(object([("prompts", Value::Array(Vec::new()))])),
            Method::ResourcesRead => {
                if params.get("uri").and_then(as_text) != Some(SETTINGS_UI) {
                    return Err(CallError::UnknownName("unknown resource"));
                }
                self.read_resource()
            }
            Method::ToolsCall => self.tool(Call::read(self, params, empty)?),
        }
    }
}

pub enum RpcError {
    Parse,
    NotObject,
    InvalidRequest,
    MethodNotFound(Str),
    InvalidParams(Str),
    Internal,
}

impl RpcError {
    pub const fn code(&self) -> i64 {
        match self {
            Self::Parse => PARSE_ERROR,
            Self::NotObject | Self::InvalidRequest => INVALID_REQUEST,
            Self::MethodNotFound(_) => METHOD_NOT_FOUND,
            Self::InvalidParams(_) => INVALID_PARAMS,
            Self::Internal => INTERNAL_ERROR,
        }
    }
    pub fn into_value(self, id: Value) -> Value {
        let code = self.code();
        let message = match self {
            Self::Parse => Str::from("invalid JSON"),
            Self::NotObject => Str::from("message must be an object"),
            Self::InvalidRequest => Str::from("invalid JSON-RPC request"),
            Self::MethodNotFound(name) => {
                let mut message = b"unknown method: ".to_vec();
                message.extend_from_slice(name.as_bytes());
                Str::from_surrogatepass(message).unwrap_or_else(|| Str::from("unknown method: "))
            }
            Self::InvalidParams(what) => what,
            Self::Internal => Str::from(GENERIC_ERROR),
        };
        object([
            ("jsonrpc", Value::from("2.0")),
            ("id", id),
            (
                "error",
                object([
                    ("code", Value::from(code)),
                    ("message", Value::Str(message)),
                ]),
            ),
        ])
    }
}
