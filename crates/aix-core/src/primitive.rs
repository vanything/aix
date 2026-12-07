pub mod action;
pub mod capability;
pub mod error;
pub mod kernel;
pub mod path;
pub mod rank;
pub mod request;
pub mod response;
pub mod router;
pub mod search;
pub mod traits;

pub use action::Action;
pub use capability::Capability;
pub use error::PrimitiveError;
pub use kernel::Kernel;
pub use path::{normalize_path, resolve_within};
pub use rank::RelevanceRanker;
pub use request::{
    DiscoverQuery, ExecRequest, PatchEdit, PrimitiveRequest, ReadAction, ReadRequest, Resource,
    SearchQuery, SearchScope, WriteAction, WriteRequest,
};
pub use response::{
    ContextLine, DirEntry, ExecOutput, FileCount, PathKind, PathMetadata, PrimitiveOutput,
    ReadOutput, SearchMatch, WriteOutput,
};
pub use router::ReadRouter;
pub use search::{
    DEFAULT_MAX_MATCHES_PER_FILE, DEFAULT_SEARCH_LIMIT, MAX_SEARCH_RESULTS, Ranker, SearchEngine,
    SearchKind, SearchMode, SearchReport,
};
pub use traits::Primitive;
