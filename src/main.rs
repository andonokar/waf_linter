use glob::glob;
use rustpython_parser::{Mode, ast::Mod};
use std::{collections::HashMap, env, fs};

mod functions;

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let mode = match args.get(1) {
        Some(name) if name == "create" || name == "sync" || name == "run" => name,
        _ => return Err("please only use create, sync or run".into()),
    };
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
    let mut flows: HashMap<String, functions::FlowType> = HashMap::new();

    let extract_tree = |tree: Mod| tree.module()
        .into_iter()
        .flat_map(|module| module.body)
        .filter_map(|body| body.function_def_stmt())
        .for_each(|fdef| match fdef.name.as_str() {
            "configure" => functions::extract_env_from_configure(&fdef, &mut env_vars),
            name if name == mode => functions::handle_create_sync_run(&fdef, &mut flows),
            _ => {}
        });
    
    all_wscripts.into_iter().for_each(extract_tree);

    let maybe_flow = args.get(2).and_then(|fl| flows.remove_entry(fl));
    let (name, flow) = match maybe_flow {
        Some((n, f)) => (n, f),
        _ => return Err("flow not found or does not exists for the specified mode".into()),
    };

    match flow {
        functions::FlowType::CtxFlow(flow) => functions::handle_simplified_sql(&mut env_vars, &flow)?,
        functions::FlowType::SqlFlow(flow) => functions::handle_simplified_sql(&mut env_vars, &flow)?,
    }
    println!("Successfully processed flow: {}", name);
    Ok(())
}
