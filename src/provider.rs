use crate::error::RpcError;

pub trait BackendProvider: Send {
    fn call_remote(&self, id: String, message: Vec<u8>) -> Result<Vec<u8>, RpcError>;
}
