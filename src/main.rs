use core::f64;
use std::collections::HashSet;
use std::fs;

#[derive(Debug, Clone, Copy)]
enum RoadType{
    Highway,
    Main,
    Residential,
}

impl RoadType {
    /// Base penalty that represents how much I dislike the road type.
    /// This is dimensionless; it will be scaled by beta in the cost function.
    fn penalty(&self) -> f64 {
        match self {
            // 2.0 shows dislike, 1.0 shows somewhat dislike, 0.0 means preferred
            RoadType::Highway => 2.0,
            RoadType:: Main => 1.0,
            RoadType::Residential => 0.0,
        }
    }
}

#[derive(Debug)]
struct Intersection{
    id: usize,
    name: &'static str,
}

#[derive(Debug)]
struct Edge{
    to: usize, //index into Graph::nodes
    length_m: f64, //meters
    speed_mps: f64, //meters per second
    num_lights: u32, // number of traffic lights on this segment
    road_type: RoadType,
}

#[derive(Debug)]
struct Graph {
    nodes: Vec<Intersection>,
    adjacency: Vec<Vec<Edge>>, //adjacency[from] = list of outgoing edges
}

impl Graph{
    fn new(nodes: Vec<Intersection>) -> Self {
        let adjacency: Vec<Vec<Edge>> = (0..nodes.len())
    .map(|_| Vec::new())
    .collect();
        Graph { nodes, adjacency }
    }

    // Adds an undirected edge between 'from' and 'to'.
    fn add_undirected_edge(&mut self, from: usize, to: usize, length_m: f64, speed_mps: f64, num_lights: u32, road_type: RoadType,){
        let edge_forward = Edge {
            to,
            length_m,
            speed_mps,
            num_lights,
            road_type,
        };

        let edge_back = Edge {
            to: from,
            length_m,
            speed_mps,
            num_lights,
            road_type,
        };

        self.adjacency[from].push(edge_forward);
        self.adjacency[to].push(edge_back);
    }
}

/// Compute the cost of traversing an edge given alpha and beta.
/// 
/// Units:
/// length_m in meters
/// speed_mps in meters per second
/// time is in seconds
/// alpha: extra seconds per light
/// beta: extra seconds per unit of road_type.penalty()

fn edge_cost(edge: &Edge, alpha: f64, beta: f64) -> f64{
    let time_seconds = edge.length_m / edge.speed_mps;

    let light_penalty = alpha * (edge.num_lights as f64);
    let road_penalty = beta * edge.road_type.penalty();

    time_seconds + light_penalty + road_penalty
}

/// Build a tiny toy city graph
/// TODO: Scale up later
fn build_toy_graph() -> Graph {
    // For now, just 5 intersections; Goal is to expand to min 25 named ones.
    let names = ["A", "B", "C", "D", "E"];

    let nodes: Vec<Intersection> = names.iter().enumerate().map(|(id, &name)| Intersection {id, name}).collect();

    let mut g = Graph::new(nodes);

    //Rough example edges with arbitrary numbers:
    //
    // A -- B -- C
    //   \  |    |
    //    \ D -- E

    let residential = RoadType::Residential;
    let main = RoadType::Main;

    // A-B: main road, longer, faster, a couple of lights
    g.add_undirected_edge(
        0, 
        1, 
        1500.0, 
        15.0, 
        3, 
        main,
    );

    // B-C: main road
    g.add_undirected_edge(1, 2, 1000.0, 13.0, 2, main);

    // A-D: residential side street, shorter, slower, fewer lights
    g.add_undirected_edge(0, 3, 900.0, 10.0, 1, residential);

    // D-B: residential connection
    g.add_undirected_edge(3, 1, 700.0, 10.0, 1, residential);

    // D-E: residential
    g.add_undirected_edge(3, 4, 800.0, 9.0, 0, residential);

    // C-E: main road
    g.add_undirected_edge(2, 4, 1200.0, 14.0, 2, main);

    g
}

/// Build a set of undirected edges that belong to the given path
/// 
/// For a path [0, 3, 1, 2], this returns the set {(0,3), (1,3), (1,2)}
/// normalized so that (a,b) always has a <= b
fn path_edge_set(path: &[usize]) -> HashSet<(usize, usize)> {
    let mut set = HashSet::new();
    for window in path.windows(2){
        let u = window[0];
        let v = window[1];
        let key = if u < v {(u,v)} else {(v,u)};
        set.insert(key);
    }
    set
}

/// Write the graph to a Graphviz DOT file, highlighting the given path
/// 
/// - 'filename': e.g. "graph.dot"
/// - 'path': sequence of node IDs along the chosen route
fn write_graphviz(graph: &Graph, path: &[usize], filename: &str){
    let mut dot = String::new();

    // Undirected graph
    dot.push_str("graph G {\n");
    dot.push_str(" layout=neato;\n");
    dot.push_str(" overlap=false;\n");
    dot.push_str(" splines=true;\n");
    dot.push_str(" node [shape=circle, fontsize=12];\n");

    // add nodes with labels = intersection names
    for node in &graph.nodes{
        dot.push_str(&format!(" {} [label=\"{}\"];\n", node.id, node.name));
    }

    // Build set of path edges for highlighting
    let path_edges = path_edge_set(path);

    // Add edges. Since the graph is undirected and adjacency has both directions,
    // only output each edge once (from < to)
    for (from, edges) in graph.adjacency.iter().enumerate(){
        for edge in edges {
            let to = edge.to;
            if from >= to{
                continue; //skip to avoid duplicates
            }

            let key = if from < to {(from, to)} else {(to, from)};
            let on_path = path_edges.contains(&key);

            if on_path {
                // Highlight chosen route
                dot.push_str(&format!(
                    " {} -- {} [color=\"red\", penwidth=3.0];\n",
                    from, to
                ));
            } else {
                // Dimmer style for non-route roads
                dot.push_str(&format!(
                    " {} -- {} [color=\"gray\", style=\"dashed\"];\n",
                    from, to
                ));
            }
        }
    }    
    dot.push_str("}\n");

    fs::write(filename, dot).expect("Faileds to write DOT file");
    println!("Wrote Graphviz DOT file to {}", filename);
}

///Dijkstra's algorithm using edge_cost() as the weight function
/// 
/// Returns:
/// - Some((total_cost, path_of_node_ids)) if a path that 'start' to 'goal' exists
/// - None if no path exists
/// 
/// Complexity: O(n^2) which is totally fine for 25 nodes but needs to change for larger implementation
fn dijkstra(
    graph: &Graph,
    start: usize,
    goal: usize,
    alpha: f64,
    beta: f64,
) -> Option<(f64, Vec<usize>)> {
    let n = graph.nodes.len();

    // Best Known distance from start to each node
    let mut dist = vec![f64::INFINITY; n];

    // Whether we've "finalized" the best path to this node
    let mut visited = vec![false; n];

    // To reconstruct the path, map where we came from
    let mut prev: Vec<Option<usize>> = vec![None; n];

    dist[start] = 0.0;

    // Repeat up to n times
    for _ in 0..n {
        // find the unvisited node with the smallest dist.
        let mut u: Option<usize> = None;
        let mut best_dist = f64::INFINITY;

        for i in 0..n {
            if !visited[i] && dist[i] < best_dist {
                best_dist = dist[i];
                u = Some(i);
            }
        }

        let u = match u{
            Some(index) => index,
            None => break, // No more reachable unvisited nodes
        };

        if u == goal {
            // When we've reached the goal with the smallest possible cost
            break;
        }

        visited[u] = true;

        // Relax all outgoing edges from u
        for edge in &graph.adjacency[u]{
            let v = edge.to;
            if visited[v]{
                continue;
            }

            let w = edge_cost(edge, alpha, beta);
            let new_dist = dist[u] + w;

            if new_dist < dist[v]{
                dist[v] = new_dist;
                prev[v] = Some(u);
            }
        }
    }

    if dist[goal] == f64::INFINITY {
        // goal is unreachable
        return None;
    }

    // Reconstruct path from goal back to start using 'prev'
    let mut path = Vec::new();
    let mut cur = goal;

    while cur != start {
        path.push(cur);
        if let Some(p) = prev[cur]{
            cur = p;
        } else {
            // No predecessor -> no path (this shouldn't normally happen)
            return None;
        }
    }

    path.push(start);
    path.reverse();

    Some((dist[goal], path))
}

/// Compute the total cost of a specific path (sequence of node ids),
/// using the same cost function as in dijkstra.
/// 
/// Panics if any step in the path doesn't correspond to a direct edge
/// (which is fine for the toy sized city)
fn path_cost(graph: &Graph, path: &[usize], alpha: f64, beta: f64) -> f64 {
    let mut total = 0.0;

    for window in path.windows(2){
        let u = window[0];
        let v = window[1];

        // Find the edge from u to v
        let edge = graph.adjacency[u].iter().find(|e| e.to == v).unwrap_or_else(|| {
            panic!(
                "No edge from {} ({}) to {} ({})",
                u, graph.nodes[u].name, v, graph.nodes[v].name
            )
        });
        total += edge_cost(edge, alpha, beta);
    }

    total
}

fn main() {
    let graph = build_toy_graph();

    // Example tuning; if you hate lights moderately and main roads a lot.
    let alpha = 5.0; // 5 seconds penalty per light
    let beta = 3.0; // 3 seconds per unit road_type.penalty()

    println!("Intersections:");
    for node in &graph.nodes {
        println!("  {}: {}", node.id, node.name);
    }

    println!("\nEdges with costs (from each intersection):");
    for (from, edges) in graph.adjacency.iter().enumerate() {
        let from_name = graph.nodes[from].name;
        for edge in edges {
            let to_name = graph.nodes[edge.to].name;
            let cost = edge_cost(edge, alpha, beta);
            println!(
                "{} -> {} | length = {:.0} m, speed = {:.1} m/s, lights = {}, road = {:.?}, cost = {:.2} s",
                from_name,
                to_name,
                edge.length_m,
                edge.speed_mps,
                edge.num_lights,
                edge.road_type,
                cost
            );
        }
    }

    // testing the best route algo: from A(0) to C(2)
    let start = 0; //A
    let goal = 2; //C

    println!(
        "\nDijkstra from {} to {} (alpha = {}, beta {}):",
        graph.nodes[start].name,
        graph.nodes[goal].name,
        alpha,
        beta
    );

    match dijkstra(&graph, start, goal, alpha, beta){
        Some((total_cost, path)) => {
            // Convert node ids to intersection names
            print!(" Path: ");
            for (i, node_id) in path.iter().enumerate() {
                if i > 0 {
                    print!(" -> ");
                }
                print!("{}", graph.nodes[*node_id].name);
            }
            println!();
            println!(" Total cost: {:.2} s", total_cost);
        }
        None => {
            println!(" No path found.")
        }
    }
    let path_main = [0usize, 1, 2]; //A->B->C
    let path_size = [0usize, 3, 1, 2]; //A->D->B->C

    let cost_main = path_cost(&graph, &path_main, alpha, beta);
    let cost_size = path_cost(&graph, &path_size, alpha, beta);

    println!("\nManual path comparison (same alpha and beta):");
    println!(" Path A->B->C cost: {:.2} s", cost_main);
    println!(" Path A->D->B->C cost: {:.2} s", cost_size);

    // After Dijkstra:
    println!(
        "\nDijkstra from {} to {} (alpha = {}, beta {})",
        graph.nodes[start].name,
        graph.nodes[goal].name,
        alpha,
        beta
    );

    let mut found_path: Option<Vec<usize>> = None;

    match dijkstra(&graph, start, goal, alpha, beta) {
        Some((total_cost, path)) => {
            print!(" Path: ");
            for (i, node_id) in path.iter().enumerate() {
                if i > 0 {
                    print!(" -> ");
                }
                print!("{}", graph.nodes[*node_id].name);
            }
            println!();
            println!(" Total cost: {:.2} s", total_cost);

            found_path = Some(path);
        }
        None => {
            println!(" No path found.");
        }
    }

    // If we found a path, export a DOT file highlighting it.
    if let Some(path) = found_path {
        write_graphviz(&graph, &path, "graph.dot");
    }
}
