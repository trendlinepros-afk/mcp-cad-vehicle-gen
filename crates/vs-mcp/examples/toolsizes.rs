fn main() {
    let l = vs_mcp::tools::list();
    let mut v: Vec<(usize, String)> = l
        .iter()
        .map(|t| {
            (
                serde_json::to_string(t).unwrap().len(),
                t["name"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    v.sort();
    let total: usize = v.iter().map(|x| x.0).sum();
    println!("{} tools, {} bytes", v.len(), total);
    for (n, name) in v.iter().rev() {
        println!("{n:6} {name}");
    }
}
