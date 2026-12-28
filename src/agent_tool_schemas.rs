//! MCP/AI tool catalog: schema helpers, read-only/stateless classification,
//! and the complete tool definition list assembled from domain schema modules.

use crate::json::Json;

pub(crate) fn tool_def(
    name: &str,
    description: &str,
    props: Vec<(&str, Json)>,
    required: Vec<&str>,
) -> Json {
    let mut schema = vec![
        ("type", Json::str("object")),
        ("properties", Json::obj(props)),
    ];
    if !required.is_empty() {
        schema.push((
            "required",
            Json::Array(required.into_iter().map(Json::str).collect()),
        ));
    }
    Json::obj(vec![
        ("name", Json::str(name)),
        ("description", Json::str(description)),
        ("inputSchema", Json::obj(schema)),
    ])
}

pub(crate) fn prop(ty: &str, desc: &str) -> Json {
    Json::obj(vec![
        ("type", Json::str(ty)),
        ("description", Json::str(desc)),
    ])
}

/// Read-only inspection/analysis tools that never modify the module or push
/// undo snapshots. Shared by AI Assist and the live MCP bridge.
pub fn is_read_only_tool(name: &str) -> bool {
    matches!(
        name,
        "get_song_summary"
            | "list_scales"
            | "get_scale"
            | "describe_scale"
            | "list_instruments"
            | "get_instrument"
            | "list_presets"
            | "list_effects"
            | "get_pattern"
            | "get_grid"
            | "get_matrix_orders"
            | "get_master_fx"
            | "analyze_audio"
            | "analyze_mix"
            | "analyze_spectrum"
            | "analyze_masking"
            | "analyze_clipping"
            | "compare_stems"
            | "analyze_arrangement"
            | "analyze_composition"
            | "critique_song"
            | "critique_melody"
            | "analyze_timbre"
            | "analyze_instrument"
            | "get_agent_guide"
            | "get_mixer_state"
            | "get_routing"
    )
}

/// Tools that never change the in-memory module: read-only inspection and
/// analysis plus file exports (which write to disk only). Live MCP/AI bridges
/// use this to avoid committing a module snapshot or recording an undo step.
pub fn is_stateless_tool(name: &str) -> bool {
    is_read_only_tool(name)
        || matches!(
            name,
            "export_wav" | "export_mod" | "export_stems" | "export_midi"
        )
}

/// Complete MCP tool schema list exposed by `loomtrak mcp` and in-app AI Assist.
pub fn tool_definitions() -> Json {
    let mut tools = Vec::new();
    tools.extend(crate::agent_schemas_inspect::tool_defs());
    tools.extend(crate::agent_schemas_core::tool_defs());
    tools.extend(crate::agent_schemas_ext::tool_defs());
    tools.extend(crate::agent_schemas_music::tool_defs());
    tools.push(tool_def(
        "undo",
        "Revert the last AI/GUI edit.",
        vec![],
        vec![],
    ));
    tools.push(tool_def(
        "redo",
        "Re-apply the last undone edit (--live GUI mode).",
        vec![],
        vec![],
    ));
    Json::Array(tools)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;

    #[test]
    fn new_tools_are_schema_listed_and_classified() {
        let defs = tool_definitions();
        let arr = defs.as_array().unwrap();
        let names: Vec<&str> = arr
            .iter()
            .filter_map(|t| t.get("name").and_then(Json::as_str))
            .collect();
        let mut uniq = names.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), names.len(), "duplicate tool names");
        assert!(
            arr.len() >= 60,
            "expected at least 60 tools, got {}",
            arr.len()
        );
        for name in [
            "get_agent_guide",
            "get_mixer_state",
            "analyze_mix",
            "analyze_spectrum",
            "analyze_masking",
            "analyze_clipping",
            "compare_stems",
            "analyze_arrangement",
            "batch_transform",
            "arrange_song",
            "edit_arrangement",
            "slice_sample",
            "render_to_sample",
            "remove_instruments",
            "export_midi",
            "get_routing",
            "set_routing",
            "set_automation",
            "write_track",
            "analyze_composition",
            "create_starter",
            "create_grid_kit",
            "create_sid_kit",
            "create_grid_from_sid_presets",
            "generate_drums",
            "get_grid",
            "set_grid_column_instrument",
            "replace_instrument",
        ] {
            assert!(names.contains(&name), "missing schema for {name}");
            assert!(
                arr.iter()
                    .find(|t| t.get("name").and_then(Json::as_str) == Some(name))
                    .and_then(|t| t.get("description"))
                    .and_then(Json::as_str)
                    .is_some_and(|d| !d.is_empty()),
                "empty description for {name}"
            );
        }
        for read in [
            "get_agent_guide",
            "get_mixer_state",
            "analyze_mix",
            "analyze_spectrum",
            "analyze_masking",
            "analyze_clipping",
            "compare_stems",
            "analyze_arrangement",
            "analyze_composition",
            "critique_song",
            "get_grid",
            "get_routing",
        ] {
            assert!(is_read_only_tool(read), "{read} should be read-only");
            assert!(is_stateless_tool(read), "{read} should be stateless");
        }
        for mutating in [
            "set_routing",
            "set_automation",
            "batch_transform",
            "transform_pattern",
            "arrange_song",
            "edit_arrangement",
            "slice_sample",
            "render_to_sample",
            "remove_instruments",
            "edit_sample",
            "write_track",
            "create_starter",
            "create_grid_kit",
            "create_sid_kit",
            "create_grid_from_sid_presets",
            "generate_drums",
            "set_grid_column_instrument",
            "replace_instrument",
        ] {
            assert!(
                !is_read_only_tool(mutating),
                "{mutating} must not be read-only"
            );
            assert!(!is_stateless_tool(mutating), "{mutating} must be stateful");
        }
        assert!(is_stateless_tool("export_midi"));
        assert!(!is_stateless_tool("save_song"));
    }
}
