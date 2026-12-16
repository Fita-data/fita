//! The tools as an MCP server, with `rmcp`.

use std::sync::Arc;
use std::time::Instant;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{tool, tool_handler, tool_router, ServerHandler, ServiceExt};

use crate::tools::{
    DomainArgs, ExplainArgs, RecordArgs, ReviewArgs, SearchArgs, SourceIdArgs, TaxIdArgs, Tools,
};
use crate::{McpError, Reply, ToolError};

/// The MCP server over [`Tools`].
#[derive(Clone)]
pub struct FitaServer {
    tools: Arc<Tools>,
    instructions: String,
}

impl FitaServer {
    /// A server over `tools`.
    pub fn new(tools: Tools) -> Self {
        let instructions = tools.instructions();
        Self {
            tools: Arc::new(tools),
            instructions,
        }
    }
}

/// The result of a tool, with a line on stderr that names the tool, its
/// time and how many results it gave, and no values.
fn answer(tool: &str, start: Instant, result: Result<Reply, ToolError>) -> CallToolResult {
    let millis = start.elapsed().as_millis();
    match result {
        Ok(reply) => {
            let count = ["results", "items", "domains", "source_ids", "findings"]
                .iter()
                .find_map(|key| reply.json.get(key).and_then(|v| v.as_array()).map(Vec::len))
                .unwrap_or(1);
            eprintln!("fita mcp: {tool} {millis} ms, {count} results");
            let mut result = CallToolResult::structured(reply.json);
            result.content = vec![ContentBlock::text(reply.text)];
            result
        }
        Err(error) => {
            eprintln!("fita mcp: {tool} {millis} ms, error");
            CallToolResult::error(vec![ContentBlock::text(error.0)])
        }
    }
}

#[tool_router]
impl FitaServer {
    #[tool(
        description = "List the domains of the project (such as customers or suppliers): their attributes, which are personal, their sources, and when they last ran with how many records and golden records.",
        annotations(title = "List domains", read_only_hint = true, open_world_hint = false)
    )]
    async fn list_domains(&self) -> CallToolResult {
        answer("list_domains", Instant::now(), self.tools.list_domains())
    }

    #[tool(
        description = "Find golden records: does this company or person already exist? A query that is a valid tax id or IBAN, a phone or an email is looked up exactly (an email or phone is found even when masked); anything else is compared with the names. Best first, 20 results by default, 100 at most. Values of personal attributes are masked (a***@e***.example) unless the server runs with --allow-personal.",
        annotations(
            title = "Search golden records",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn search_records(&self, Parameters(args): Parameters<SearchArgs>) -> CallToolResult {
        answer(
            "search_records",
            Instant::now(),
            self.tools.search_records(args),
        )
    }

    #[tool(
        description = "Get a golden record: each value with the source record it came from and the strategy that chose it, and its members. A retired id is followed to the golden record it now belongs to, and the answer says so. Values of personal attributes are masked (a***@e***.example) unless the server runs with --allow-personal.",
        annotations(
            title = "Get golden record",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_record(&self, Parameters(args): Parameters<RecordArgs>) -> CallToolResult {
        answer("get_record", Instant::now(), self.tools.get_record(args))
    }

    #[tool(
        description = "List the source records of a golden record as source/id, such as billing/1000, to look it up in the source systems.",
        annotations(
            title = "Get source ids",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_source_ids(&self, Parameters(args): Parameters<RecordArgs>) -> CallToolResult {
        answer(
            "get_source_ids",
            Instant::now(),
            self.tools.get_source_ids(args),
        )
    }

    #[tool(
        description = "Find the golden record of a record of a source system, given its source and id. Values of personal attributes are masked (a***@e***.example) unless the server runs with --allow-personal.",
        annotations(
            title = "Find by source id",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn find_by_source_id(
        &self,
        Parameters(args): Parameters<SourceIdArgs>,
    ) -> CallToolResult {
        answer(
            "find_by_source_id",
            Instant::now(),
            self.tools.find_by_source_id(args),
        )
    }

    #[tool(
        description = "Explain a golden record (where each value comes from and which rules joined its records), or a pair of records given as left and right (every rule on the two, and why they were joined or kept apart). The same as fita explain. Values of personal attributes are masked (a***@e***.example) unless the server runs with --allow-personal.",
        annotations(title = "Explain", read_only_hint = true, open_world_hint = false)
    )]
    async fn explain(&self, Parameters(args): Parameters<ExplainArgs>) -> CallToolResult {
        answer("explain", Instant::now(), self.tools.explain(args))
    }

    #[tool(
        description = "List the pairs of records waiting for a person to decide whether they are the same entity, highest confidence first, with both records. 20 by default, 100 at most. This server cannot decide them: that is done with fita review. Values of personal attributes are masked (a***@e***.example) unless the server runs with --allow-personal.",
        annotations(
            title = "List review items",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_review_items(&self, Parameters(args): Parameters<ReviewArgs>) -> CallToolResult {
        answer(
            "list_review_items",
            Instant::now(),
            self.tools.list_review_items(args),
        )
    }

    #[tool(
        description = "Check a tax id offline with the country pack of the project: valid or not, its kind (such as cif or nif), its normalized form and why it is not valid. It does not ask any official register.",
        annotations(title = "Check tax id", read_only_hint = true, open_world_hint = false)
    )]
    async fn check_tax_id(&self, Parameters(args): Parameters<TaxIdArgs>) -> CallToolResult {
        answer(
            "check_tax_id",
            Instant::now(),
            self.tools.check_tax_id(args),
        )
    }

    #[tool(
        description = "Data quality of a domain, as fita diagnose: records, golden records, duplication, and each finding (duplicates, placeholder tax ids, shared identifiers, conflicts) with its count.",
        annotations(title = "Domain stats", read_only_hint = true, open_world_hint = false)
    )]
    async fn stats(&self, Parameters(args): Parameters<DomainArgs>) -> CallToolResult {
        answer("stats", Instant::now(), self.tools.stats(args))
    }
}

#[tool_handler]
impl ServerHandler for FitaServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                Implementation::new("fita", env!("CARGO_PKG_VERSION"))
                    .with_title("Fita")
                    .with_description("Golden records of a Fita project, read only"),
            )
            .with_instructions(self.instructions.clone())
    }
}

/// Serves `tools` over stdio until the client closes it.
pub(crate) async fn serve(tools: Tools) -> Result<(), McpError> {
    let server = FitaServer::new(tools);
    let running = server
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|error| McpError::Protocol(error.to_string()))?;
    running
        .waiting()
        .await
        .map_err(|error| McpError::Protocol(error.to_string()))?;
    Ok(())
}
