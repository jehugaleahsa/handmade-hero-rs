use serde::{Deserialize, Serialize};

/// A region of the world that has been generated.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Chunk;
