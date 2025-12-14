use crate::{dispatcher::Dispatcher, error::RpcError};

pub type Handler = fn(&Dispatcher, Vec<u8>) -> Result<Vec<u8>, RpcError>;
