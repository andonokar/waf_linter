use glob::glob;
use rustpython_parser::{Mode, ast::Mod};
use std::{collections::HashMap, fs};
use serde::{Deserialize, Serialize};
use serde_json;
mod functions;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Vlad {
    pub name: String,
    #[serde(rename = "type")]
    pub type_of: String,
    pub description: Option<String>,
    pub maintainers: Option<Vec<String>>,
    pub authors: Option<Vec<String>>,
}

fn main() -> Result<(), String> {
    let pattern = "/Users/anderson.lima/PycharmProjects/cci-dwh-flows/**/wscript";
    let all_files = glob(pattern).expect("Failed to read glob pattern");
    let all_wscripts = all_files
        .map(|file| fs::read_to_string(file.unwrap()).expect("cannot read file"))
        .map(|content| {
            rustpython_parser::parse(&content, Mode::Module, "<embedded>")
                .expect("failed to parse file")
        })
        .collect::<Vec<_>>();

    let mut env_vars: Vec<String> = vec![];
    let mut sync_flows: HashMap<String, functions::Flow> = HashMap::new();
    let mut run_flows: HashMap<String, functions::Flow> = HashMap::new();

    let extract_tree = |tree: Mod| tree.module()
        .into_iter()
        .flat_map(|module| module.body)
        .filter_map(|body| body.function_def_stmt())
        .for_each(|fdef| match fdef.name.as_str() {
            // "configure" => functions::extract_env_from_configure(&fdef, &mut env_vars),
            "sync" => functions::handle_create_sync_run(&fdef, &mut sync_flows),
            "run" => functions::handle_create_sync_run(&fdef, &mut run_flows),
            _ => {}
        });
    
    all_wscripts.into_iter().for_each(extract_tree);

    let sync_objects = sync_flows.iter().map(|(name, function)| {
        Vlad {
            name: name.clone(),
            type_of: "sync".to_string(),
            description: Some(format!("Flow extracted from wscript: {}", name)),
            maintainers: Some(vec!["anderson.lima".to_string()]),
            authors: Some(vec!["anderson.lima".to_string()]),
        }
    });

    let run_objects = run_flows.iter().map(|(name, function)| {
        Vlad {
            name: name.clone(),
            type_of: "run".to_string(),
            description: extract_description(function),
            maintainers: extract_vectors(function, "_maintainers"),
            authors: extract_vectors(function, "_authors"),
        }
    });
    let all_objects: Vec<Vlad> = sync_objects.chain(run_objects).collect();
    let json_output = serde_json::to_string_pretty(&all_objects).expect("Failed to serialize to JSON");
    println!("{}", json_output);
    Ok(())
}


fn extract_description(func: &functions::Flow) -> Option<String> {
    func.args.get("_description")?.as_constant_expr()?.value.as_str().cloned()
}

fn extract_vectors(func: &functions::Flow, name: &str) -> Option<Vec<String>> {
    let expr = func.args.get(name)?;
    let list_expr = expr.as_list_expr()?;
    let maintainers = list_expr.elts.iter().filter_map(|e| {
        e.as_constant_expr()?.value.as_str().cloned()
    }).collect();
    Some(maintainers)
}
