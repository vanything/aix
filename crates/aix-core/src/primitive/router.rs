use std::sync::Arc;

use async_trait::async_trait;

use super::capability::Capability;
use super::error::PrimitiveError;
use super::rank::RelevanceRanker;
use super::request::{PrimitiveRequest, ReadAction};
use super::response::{PrimitiveOutput, ReadOutput};
use super::search::{MAX_SEARCH_RESULTS, Ranker, SearchEngine, SearchMode};
use super::traits::Primitive;

pub struct ReadRouter {
    base: Arc<dyn Primitive>,
    engines: Vec<Arc<dyn SearchEngine>>,
    ranker: Arc<dyn Ranker>,
}

impl ReadRouter {
    pub fn new(base: Arc<dyn Primitive>) -> Self {
        Self {
            base,
            engines: Vec::new(),
            ranker: Arc::new(RelevanceRanker),
        }
    }

    pub fn with_engine(mut self, engine: Arc<dyn SearchEngine>) -> Self {
        self.engines.push(engine);
        self
    }

    pub fn with_ranker(mut self, ranker: Arc<dyn Ranker>) -> Self {
        self.ranker = ranker;
        self
    }
}

#[async_trait]
impl Primitive for ReadRouter {
    fn capability(&self) -> Capability {
        Capability::Read
    }

    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError> {
        let PrimitiveRequest::Read(request) = request else {
            return Err(PrimitiveError::Unsupported(
                "read router received a non-read request".to_string(),
            ));
        };
        let ReadAction::Search(query) = &request.action else {
            return self.base.invoke(PrimitiveRequest::Read(request)).await;
        };

        let engine = self
            .engines
            .iter()
            .find(|engine| engine.supports(query.kind))
            .ok_or_else(|| {
                PrimitiveError::Unsupported(format!(
                    "no search engine is registered for kind `{}`",
                    query.kind
                ))
            })?;
        let report = engine
            .search(&request.path, query, request.cancel.clone())
            .await?;
        if request.cancel.is_cancelled() {
            return Err(PrimitiveError::Cancelled);
        }

        let output = match query.mode {
            SearchMode::Files => {
                let mut files = report.files;
                files.sort();
                ReadOutput::Paths {
                    paths: files,
                    truncated: report.truncated,
                }
            }
            SearchMode::Count => {
                let mut counts = report.counts;
                counts.sort_by(|a, b| a.path.cmp(&b.path));
                let total = counts.iter().map(|count| count.count).sum();
                ReadOutput::Counts {
                    counts,
                    total,
                    truncated: report.truncated,
                }
            }
            SearchMode::Matches => {
                let mut matches = report.matches;
                matches.sort_by(|a, b| {
                    a.path
                        .cmp(&b.path)
                        .then_with(|| a.line.cmp(&b.line))
                        .then_with(|| a.column.cmp(&b.column))
                });
                let total = matches.len();
                self.ranker.rank(&mut matches, query.effective_limit());
                let truncated =
                    report.truncated || total > matches.len() || total >= MAX_SEARCH_RESULTS;
                tracing::debug!(
                    total,
                    returned = matches.len(),
                    kind = %query.kind,
                    "search finished"
                );
                ReadOutput::Matches {
                    matches,
                    total,
                    truncated,
                }
            }
        };

        Ok(PrimitiveOutput::Read(output))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::cancel::CancelToken;
    use crate::policy::{AllowAll, WorkspacePolicy};
    use crate::primitive::{
        FileCount, Kernel, PrimitiveError, ReadOutput, ReadRequest, SearchKind, SearchMatch,
        SearchQuery, SearchReport,
    };

    struct StubBase;

    #[async_trait]
    impl Primitive for StubBase {
        fn capability(&self) -> Capability {
            Capability::Read
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Read(ReadRequest {
                    action: ReadAction::Inspect,
                    ..
                }) => Ok(PrimitiveOutput::Read(ReadOutput::Metadata(
                    crate::primitive::PathMetadata {
                        kind: crate::primitive::PathKind::File,
                        size: Some(1),
                        modified: None,
                    },
                ))),
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct StubEngine;

    #[async_trait]
    impl SearchEngine for StubEngine {
        fn supports(&self, kind: SearchKind) -> bool {
            matches!(kind, SearchKind::Text | SearchKind::Regex)
        }

        async fn search(
            &self,
            path: &Path,
            query: &SearchQuery,
            cancel: CancelToken,
        ) -> Result<SearchReport, PrimitiveError> {
            if cancel.is_cancelled() {
                return Err(PrimitiveError::Cancelled);
            }
            assert_eq!(path, Path::new("src"));
            let count = if query.pattern == "many" { 7 } else { 2 };
            let mut report = SearchReport::default();
            match query.mode {
                SearchMode::Files => {
                    report.files = (0..count)
                        .map(|index| PathBuf::from(format!("src/{index}.rs")))
                        .collect();
                }
                SearchMode::Count => {
                    report.counts = (0..count)
                        .map(|index| FileCount {
                            path: PathBuf::from(format!("src/{index}.rs")),
                            count: 3,
                        })
                        .collect();
                }
                SearchMode::Matches => {
                    report.matches = (0..count)
                        .map(|index| SearchMatch {
                            path: PathBuf::from(format!("src/{index}.rs")),
                            line: 1,
                            column: 1,
                            preview: query.pattern.clone(),
                            before: Vec::new(),
                            after: Vec::new(),
                            score: 0,
                        })
                        .collect();
                }
            }
            Ok(report)
        }
    }

    fn router() -> ReadRouter {
        ReadRouter::new(Arc::new(StubBase)).with_engine(Arc::new(StubEngine))
    }

    fn kernel(router: ReadRouter) -> Kernel {
        Kernel::new(
            Arc::new(router),
            Arc::new(StubBase),
            Arc::new(StubBase),
            Arc::new(AllowAll),
        )
    }

    async fn read(kernel: &Kernel, request: ReadRequest) -> ReadOutput {
        match kernel
            .invoke(PrimitiveRequest::Read(request))
            .await
            .unwrap()
        {
            PrimitiveOutput::Read(output) => output,
            _ => panic!("unexpected output"),
        }
    }

    #[tokio::test]
    async fn routes_search_to_a_supporting_engine() {
        let output = read(
            &kernel(router()),
            ReadRequest::search("src", SearchQuery::literal("needle")),
        )
        .await;
        let ReadOutput::Matches { matches, total, .. } = output else {
            panic!("expected matches");
        };
        assert_eq!(total, 2);
        assert_eq!(matches.len(), 2);
    }

    #[tokio::test]
    async fn ranks_and_truncates_beyond_the_limit() {
        let query = SearchQuery {
            limit: 3,
            ..SearchQuery::literal("many")
        };
        let output = read(&kernel(router()), ReadRequest::search("src", query)).await;
        let ReadOutput::Matches {
            matches,
            total,
            truncated,
        } = output
        else {
            panic!("expected matches");
        };
        assert_eq!(total, 7);
        assert_eq!(matches.len(), 3);
        assert!(truncated);
    }

    #[tokio::test]
    async fn routes_files_and_count_modes() {
        let files = read(
            &kernel(router()),
            ReadRequest::search(
                "src",
                SearchQuery {
                    mode: SearchMode::Files,
                    ..SearchQuery::literal("needle")
                },
            ),
        )
        .await;
        let ReadOutput::Paths { paths, .. } = files else {
            panic!("expected paths");
        };
        assert_eq!(
            paths,
            [PathBuf::from("src/0.rs"), PathBuf::from("src/1.rs")]
        );

        let counts = read(
            &kernel(router()),
            ReadRequest::search(
                "src",
                SearchQuery {
                    mode: SearchMode::Count,
                    ..SearchQuery::literal("needle")
                },
            ),
        )
        .await;
        let ReadOutput::Counts { counts, total, .. } = counts else {
            panic!("expected counts");
        };
        assert_eq!(total, 6);
        assert_eq!(counts[0].count, 3);
    }

    #[tokio::test]
    async fn rejects_kinds_without_an_engine() {
        let result = kernel(router())
            .invoke(PrimitiveRequest::Read(ReadRequest::search(
                "src",
                SearchQuery {
                    kind: SearchKind::Symbol,
                    ..SearchQuery::default()
                },
            )))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Unsupported(_))));
    }

    #[tokio::test]
    async fn passes_other_actions_to_the_base_primitive() {
        let output = read(&kernel(router()), ReadRequest::inspect("src")).await;
        assert!(matches!(output, ReadOutput::Metadata(_)));
    }

    #[tokio::test]
    async fn reports_cancellation() {
        let cancel = CancelToken::new();
        cancel.cancel();
        let result = kernel(router())
            .invoke(PrimitiveRequest::Read(
                ReadRequest::search("src", SearchQuery::literal("x")).with_cancel(cancel),
            ))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Cancelled)));
    }

    #[tokio::test]
    async fn authorizes_the_search_root() {
        let kernel = Kernel::new(
            Arc::new(router()),
            Arc::new(StubBase),
            Arc::new(StubBase),
            Arc::new(WorkspacePolicy::new(
                std::env::temp_dir().join("aix-router-policy"),
                false,
            )),
        );
        let result = kernel
            .invoke(PrimitiveRequest::Read(ReadRequest::search(
                "../outside",
                SearchQuery::literal("x"),
            )))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Denied(_))));
    }
}
