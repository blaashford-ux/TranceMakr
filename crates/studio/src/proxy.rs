//! What Claude's connector serves. It can describe the tools by itself, so the
//! app is only opened when a tool is actually used.

use crate::{link, server};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ListToolsResult, PaginatedRequestParams, ServerConfig,
};
use rmcp::service::{RequestContext, RoleClient, RoleServer, RunningService};
use rmcp::{ErrorData, ServerHandler, ServiceExt};
use std::io;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::Mutex;

type App = RunningService<RoleClient, ()>;
type Launch = Box<dyn Fn() -> io::Result<()> + Send + Sync>;

pub struct Proxy {
    link_file: PathBuf,
    launch: Launch,
    app: Mutex<Option<App>>,
}

impl Proxy {
    pub fn new(
        link_file: PathBuf,
        launch: impl Fn() -> io::Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self {
            link_file,
            launch: Box::new(launch),
            app: Mutex::new(None),
        }
    }

    async fn open(&self) -> io::Result<App> {
        let mut stream = link::connect(&self.link_file).await;
        if stream.is_none() {
            (self.launch)()?;
            for _ in 0..80 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                stream = link::connect(&self.link_file).await;
                if stream.is_some() {
                    break;
                }
            }
        }
        let stream = stream.ok_or_else(|| {
            io::Error::other("TranceMakr did not open. Open it from the Start menu and try again.")
        })?;
        ().serve(stream.into_split())
            .await
            .map_err(io::Error::other)
    }
}

impl ServerHandler for Proxy {
    fn get_info(&self) -> ServerConfig {
        server::info()
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(server::tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let mut app = self.app.lock().await;
        // The person may have closed the window since the last request.
        if app.as_ref().is_some_and(|a| a.is_transport_closed()) {
            *app = None;
        }
        if app.is_none() {
            let opened = self
                .open()
                .await
                .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
            *app = Some(opened);
        }
        let Some(running) = app.as_ref() else {
            return Err(ErrorData::internal_error("no connection", None));
        };
        match running.call_tool(request).await {
            Ok(result) => Ok(result.into()),
            Err(e) => {
                // Not retried: the change may already have happened.
                *app = None;
                Err(ErrorData::internal_error(
                    format!(
                        "lost contact with TranceMakr ({e}). Check what changed, then try again."
                    ),
                    None,
                ))
            }
        }
    }
}
