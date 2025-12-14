pub enum RpcError {
    UnableToEstablishConnection,
    MismatchedParams,
    MismatchedReturn,
    InvalidMessage,
    NoSuchProcedure,
    EncodeError,
}
