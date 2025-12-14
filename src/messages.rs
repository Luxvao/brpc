use bincode::{Decode, Encode};

#[derive(Clone, Encode, Decode, Debug)]
pub enum Message<P, R> {
    ProcedureCall { id: String, params: P },
    ProcedureResponse { id: String, ret: R },
}
