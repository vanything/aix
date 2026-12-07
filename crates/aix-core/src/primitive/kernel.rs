use std::sync::Arc;

use crate::audit::{AuditDecision, AuditEvent, AuditSink};
use crate::policy::{PermissionDecision, PermissionPolicy, PermissionRequest};

use super::action::Action;
use super::capability::Capability;
use super::error::PrimitiveError;
use super::request::{ExecRequest, PrimitiveRequest, ReadRequest, Resource, WriteRequest};
use super::response::{ExecOutput, PrimitiveOutput, ReadOutput, WriteOutput};
use super::traits::Primitive;

pub struct Kernel {
    reader: Arc<dyn Primitive>,
    writer: Arc<dyn Primitive>,
    runner: Arc<dyn Primitive>,
    policy: Arc<dyn PermissionPolicy>,
    audit: Option<Arc<dyn AuditSink>>,
    session: Option<String>,
}

impl Kernel {
    pub fn new(
        reader: Arc<dyn Primitive>,
        writer: Arc<dyn Primitive>,
        runner: Arc<dyn Primitive>,
        policy: Arc<dyn PermissionPolicy>,
    ) -> Self {
        Self {
            reader,
            writer,
            runner,
            policy,
            audit: None,
            session: None,
        }
    }

    pub fn with_session(mut self, session: Option<String>) -> Self {
        self.session = session;
        self
    }

    pub fn with_audit(mut self, audit: Option<Arc<dyn AuditSink>>) -> Self {
        self.audit = audit;
        self
    }

    pub async fn invoke(
        &self,
        request: PrimitiveRequest,
    ) -> Result<PrimitiveOutput, PrimitiveError> {
        let action = request.action();
        self.authorize(action, request.resource())?;
        let primitive = match action.capability() {
            Capability::Read => &self.reader,
            Capability::Write => &self.writer,
            Capability::Execute => &self.runner,
        };
        primitive.invoke(request).await
    }

    fn authorize(&self, action: Action, resource: Resource) -> Result<(), PrimitiveError> {
        let capability = action.capability();
        let request = PermissionRequest {
            capability,
            action,
            resource: resource.clone(),
            session: self.session.clone(),
        };
        let decision = self.policy.check(&request);

        if let Some(audit) = &self.audit {
            audit.record(AuditEvent {
                capability,
                action,
                resource,
                decision: match &decision {
                    PermissionDecision::Allow => AuditDecision::Allow,
                    PermissionDecision::Deny { reason } => AuditDecision::Deny {
                        reason: reason.clone(),
                    },
                },
                session: self.session.clone(),
            });
        }

        match decision {
            PermissionDecision::Allow => Ok(()),
            PermissionDecision::Deny { reason } => Err(PrimitiveError::Denied(reason)),
        }
    }

    pub async fn read(&self, request: ReadRequest) -> Result<ReadOutput, PrimitiveError> {
        match self.invoke(PrimitiveRequest::Read(request)).await? {
            PrimitiveOutput::Read(output) => Ok(output),
            _ => Err(PrimitiveError::Failed(
                "unexpected primitive output".to_string(),
            )),
        }
    }

    pub async fn write(&self, request: WriteRequest) -> Result<WriteOutput, PrimitiveError> {
        match self.invoke(PrimitiveRequest::Write(request)).await? {
            PrimitiveOutput::Write(output) => Ok(output),
            _ => Err(PrimitiveError::Failed(
                "unexpected primitive output".to_string(),
            )),
        }
    }

    pub async fn execute(&self, request: ExecRequest) -> Result<ExecOutput, PrimitiveError> {
        match self.invoke(PrimitiveRequest::Execute(request)).await? {
            PrimitiveOutput::Execute(output) => Ok(output),
            _ => Err(PrimitiveError::Failed(
                "unexpected primitive output".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::audit::{AuditDecision, AuditEvent, AuditSink};
    use crate::policy::AllowAll;
    use crate::primitive::{ExecRequest, PrimitiveOutput, ReadOutput, SearchQuery};
    #[derive(Default)]
    struct MockRead {
        calls: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl Primitive for MockRead {
        fn capability(&self) -> Capability {
            Capability::Read
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Read(_) => {
                    self.calls.fetch_add(1, Ordering::SeqCst);
                    Ok(PrimitiveOutput::Read(ReadOutput::Text {
                        content: "ok".to_string(),
                        truncated: false,
                    }))
                }
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct MockWrite;

    #[async_trait::async_trait]
    impl Primitive for MockWrite {
        fn capability(&self) -> Capability {
            Capability::Write
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Write(_) => Ok(PrimitiveOutput::Write(WriteOutput {
                    bytes_written: 0,
                    edits_applied: 0,
                })),
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct MockExec;

    #[async_trait::async_trait]
    impl Primitive for MockExec {
        fn capability(&self) -> Capability {
            Capability::Execute
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Execute(_) => Ok(PrimitiveOutput::Execute(ExecOutput {
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    stdout_truncated: false,
                    stderr_truncated: false,
                })),
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct DenyAll;

    impl PermissionPolicy for DenyAll {
        fn check(&self, _request: &PermissionRequest) -> PermissionDecision {
            PermissionDecision::Deny {
                reason: "denied".to_string(),
            }
        }
    }

    #[derive(Default)]
    struct RecordingAudit {
        events: Mutex<Vec<AuditEvent>>,
    }

    impl AuditSink for RecordingAudit {
        fn record(&self, event: AuditEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    fn kernel(policy: Arc<dyn PermissionPolicy>, calls: Arc<AtomicUsize>) -> Kernel {
        Kernel::new(
            Arc::new(MockRead { calls }),
            Arc::new(MockWrite),
            Arc::new(MockExec),
            policy,
        )
    }

    fn audited_kernel(policy: Arc<dyn PermissionPolicy>, audit: &Arc<RecordingAudit>) -> Kernel {
        Kernel::new(
            Arc::new(MockRead {
                calls: Arc::default(),
            }),
            Arc::new(MockWrite),
            Arc::new(MockExec),
            policy,
        )
        .with_audit(Some(audit.clone() as Arc<dyn AuditSink>))
    }

    fn read_request() -> ReadRequest {
        ReadRequest::retrieve("file.txt")
    }

    #[tokio::test]
    async fn denies_before_invoking_the_primitive() {
        let calls = Arc::new(AtomicUsize::new(0));
        let kernel = kernel(Arc::new(DenyAll), calls.clone());
        let result = kernel.read(read_request()).await;
        assert!(matches!(result, Err(PrimitiveError::Denied(_))));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn allows_and_invokes_the_primitive() {
        let calls = Arc::new(AtomicUsize::new(0));
        let kernel = kernel(Arc::new(AllowAll), calls.clone());
        let result = kernel.read(read_request()).await;
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn execute_dispatches_commands() {
        let calls = Arc::new(AtomicUsize::new(0));
        let kernel = kernel(Arc::new(AllowAll), calls);
        let result = kernel
            .execute(ExecRequest {
                command: "echo hi".to_string(),
                cwd: None,
                timeout_secs: 30,
                ..ExecRequest::default()
            })
            .await
            .unwrap();
        assert_eq!(result.exit_code, Some(0));
    }

    #[tokio::test]
    async fn records_allow_decisions() {
        let audit = Arc::new(RecordingAudit::default());
        let kernel = audited_kernel(Arc::new(AllowAll), &audit);

        kernel.read(read_request()).await.unwrap();

        let events = audit.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0].decision, AuditDecision::Allow));
        assert_eq!(events[0].capability, Capability::Read);
        assert_eq!(events[0].action, Action::Retrieve);
    }

    #[tokio::test]
    async fn records_deny_decisions() {
        let audit = Arc::new(RecordingAudit::default());
        let kernel = audited_kernel(Arc::new(DenyAll), &audit);

        let result = kernel.read(read_request()).await;
        assert!(result.is_err());

        let events = audit.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0].decision, AuditDecision::Deny { .. }));
    }

    #[tokio::test]
    async fn records_the_action_of_the_request() {
        let audit = Arc::new(RecordingAudit::default());
        let kernel = audited_kernel(Arc::new(AllowAll), &audit);

        kernel
            .read(ReadRequest::search("src", SearchQuery::literal("fn")))
            .await
            .unwrap();

        let events = audit.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].action, Action::Search);
        assert_eq!(events[0].capability, Capability::Read);
        assert_eq!(
            events[0].resource,
            Resource::Path(std::path::PathBuf::from("src"))
        );
    }
}
