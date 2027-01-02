//! What the back-end and the front-end agree on: the intermediary article
//! format ([`doc`]), the languages ([`lang`]) and the REST payloads ([`dto`]).

pub mod doc;
pub mod dto;
pub mod lang;
pub mod scene;

pub use lang::Lang;
pub use scene::Scene;
