use std::{collections::HashMap, iter::zip};

use rustpython_parser::ast::{Expr, ExprCall, StmtFunctionDef};

pub enum FlowType {
    CtxFlow(Flow),
    SqlFlow(Flow),
}

impl FlowType {
    pub fn new(flow_type: &str, flow: Flow) -> Self {
        match flow_type {
            "ctx_flow" => Self::CtxFlow(flow),
            "sql_flow" => Self::SqlFlow(flow),
            _ => panic!("Invalid flow type"),
        }
    }
}

pub struct Flow {
    env_variable: Option<String>,
    function_def: StmtFunctionDef,
    args: HashMap<String, Expr>,
}

pub fn extract_env_from_configure(function: &StmtFunctionDef, env_vars: &mut Vec<String>) {
    let arg_name = match function.args.args.get(0) {
        Some(arg) => arg.def.arg.as_str(),
        None => return,
    };
    function
        .body
        .iter()
        .filter_map(|item| item.as_assign_stmt())
        .flat_map(|assign| &assign.targets)
        .filter_map(|target| {
            let outer_attr = target.as_attribute_expr()?;
            let inner_attr = outer_attr.value.as_attribute_expr()?;
            let root_name = inner_attr.value.as_name_expr()?;

            if inner_attr.attr.as_str() == "env" && root_name.id.as_str() == arg_name {
                Some(outer_attr.attr.to_string())
            } else {
                None
            }
        })
        .for_each(|env_var| env_vars.push(env_var));
}

pub fn handle_create_sync_run<'a>(
    function: &'a StmtFunctionDef,
    flow_map: &'a mut HashMap<String, FlowType>,
) {
    let arg_name = match function.args.args.get(0) {
        Some(arg) => arg.def.arg.as_str(),
        None => return,
    };
    handle_sql(function, flow_map);
    handle_flow(function, flow_map, arg_name);
}

fn scan_and_register_flows<P>(
    function: &StmtFunctionDef,
    flow_map: &mut HashMap<String, FlowType>,
    flow_type: &str,
    predicate: P,
) where
    P: Fn(&ExprCall) -> bool,
{
    let relevant_keywords = function
        .body
        .iter()
        .filter_map(|item| item.as_expr_stmt()?.value.as_call_expr())
        .filter(|call| predicate(call))
        .map(|call| &call.keywords);

    for keyword_arr in relevant_keywords {
        let name_opt = keyword_arr
            .iter()
            .find(|keyword| matches!(keyword.arg, Some(ref s) if s.as_str() == "name"))
            .and_then(|keyword| keyword.value.as_constant_expr()?.value.as_str());

        let env_opt = keyword_arr
            .iter()
            .find(|keyword| matches!(keyword.arg, Some(ref s) if s.as_str() == "env"))
            .and_then(|keyword| keyword.value.as_constant_expr()?.value.as_str());

        let args = keyword_arr
            .iter()
            .filter_map(|kw| kw.arg.as_ref().map(|id| (id.to_string(), kw.value.clone())))
            .collect::<HashMap<_, _>>();

        if let Some(name) = name_opt {
            flow_map.insert(
                name.clone(),
                FlowType::new(flow_type, Flow {
                    env_variable: env_opt.cloned(),
                    function_def: function.clone(),
                    args,
                }),
            );
        }
    }
}

fn handle_flow(function: &StmtFunctionDef, flow_map: &mut HashMap<String, FlowType>, arg_name: &str) {
    scan_and_register_flows(function, flow_map, "ctx_flow", |call| {
        let is_flow = call
            .func
            .as_attribute_expr()
            .is_some_and(|attr| attr.attr.as_str() == "flow");

        let is_ctx = call
            .func
            .as_attribute_expr()
            .and_then(|attr| attr.value.as_name_expr())
            .is_some_and(|name| name.id.as_str() == arg_name);

        is_flow && is_ctx
    });
}

fn handle_sql(function: &StmtFunctionDef, flow_map: &mut HashMap<String, FlowType>) {
    scan_and_register_flows(function, flow_map, "sql_flow", |call| {
        matches!(
            &*call.func,
            Expr::Name(name) if name.id.as_str() == "sql"
        )
    });
}

pub fn handle_simplified_sql(vars: &mut Vec<String>, flow: &Flow) -> Result<(), String> {
    let mut used_vars: Vec<String> = Vec::new();
    let mut sql_to_parse: Vec<String> = Vec::new();
    let maybe_variables = flow
        .args
        .get("variables")
        .and_then(|expr| expr.as_dict_expr());
    let maybe_vec_variables = maybe_variables.map(|dict| zip(&dict.keys, &dict.values));
    maybe_vec_variables.into_iter().try_for_each(|mut zip| {
        zip.try_for_each(|(key, value)| {
            let key = key
                .as_ref()
                .unwrap()
                .as_constant_expr()
                .unwrap()
                .value
                .as_str()
                .unwrap();
            vars.push(key.clone());
            let value = value.as_constant_expr().unwrap().value.as_str().unwrap();
            let vars_used = parse_sql(&value);
            vars_used
                .iter()
                .map(|x| x.to_string())
                .filter(|string| !vars.contains(string))
                .try_for_each(|variable| Err(format!("variable {} is not present", variable)))
        })
    })?;
    Ok(())
}

fn parse_sql(sql: &str) -> Vec<&str> {
    let mut results = Vec::new();
    let mut cursor = 0;

    while let Some(start) = sql[cursor..].find("${") {
        let absolute_start = cursor + start;

        if let Some(end) = sql[absolute_start..].find("}") {
            let absolute_end = absolute_start + end;

            let content = &sql[absolute_start + 2..absolute_end];
            results.push(content);

            cursor = absolute_end + 1;
        } else {
            break;
        }
    }
    results
}

pub fn handle_ctx_flow(vars: &mut Vec<String>, flow: &Flow) -> Result<(), String> {
    Ok(())
}

pub fn traverse_source(flow: &Flow) -> Vec<String> {
    todo!()
}