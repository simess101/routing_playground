use core::f64;
use std::collections::HashSet;
use std::fs;
use eframe::egui;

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
    x: f64, // layout x-coordinate
    y: f64, // layout y-coordinate
}

#[derive(Debug)]
struct Edge{
    to: usize, //index into Graph::nodes
    length_m: f64, //meters
    speed_mps: f64, //meters per second
    num_lights: u32, // number of traffic lights on this segment
    road_type: RoadType,
    closed: bool, // if true, this edge is "closed" and not usable
    traffic_multiplier: f64, // >=1.0 means slower due to traffic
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
            closed: false,
            traffic_multiplier: 1.0,
        };

        let edge_back = Edge {
            to: from,
            length_m,
            speed_mps,
            num_lights,
            road_type,
            closed: false,
            traffic_multiplier: 1.0,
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
    if edge.closed {
        // Treat closed roads as unusable.
        return f64::INFINITY;
    }

    let base_time = (edge.length_m/ edge.speed_mps) * edge.traffic_multiplier;

    let light_penalty = alpha * (edge.num_lights as f64);
    let road_penalty = beta * edge.road_type.penalty();

    base_time + light_penalty + road_penalty
}

/// Build a tiny toy city graph
/// TODO: Scale up later
fn build_toy_graph() -> Graph {
    // Layout idea (roughly):
    //
    //      D(3)
    // A(0)   B(1)     E(4)
    //      C(2)
    //
    // Coordinates are arbitrary; just for visualization.

    let nodes = vec![
        Intersection { id: 0, name: "A", x: 0.0, y: 0.0 },
        Intersection { id: 1, name: "B", x: 2.0, y: 1.0 },
        Intersection { id: 2, name: "C", x: 4.0, y: 0.0 },
        Intersection { id: 3, name: "D", x: 2.0, y: 3.0 },
        Intersection { id: 4, name: "E", x: 4.0, y: 3.0 },
    ];

    let mut g = Graph::new(nodes);

    // A -- B -- C
    //   \  |    |
    //    \ D -- E

    let residential = RoadType::Residential;
    let main = RoadType::Main;

    // A-B: main road, longer, faster, a couple of lights
    g.add_undirected_edge(0, 1, 1500.0, 15.0, 3, main);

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
    for node in &graph.nodes {
    // pos="x,y!" tells Graphviz to place the node at (x, y) exactly.
    dot.push_str(&format!(
        "  {} [label=\"{}\", pos=\"{},{}!\"];\n",
        node.id, node.name, node.x, node.y
    ));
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
        for edge in &graph.adjacency[u] {
            let v = edge.to;
            if visited[v] {
                continue;
            }

            let w = edge_cost(edge, alpha, beta);
            if !w.is_finite() {
                // Closed road → skip
                continue;
            }

            let new_dist = dist[u] + w;

            if new_dist < dist[v] {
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
/// Base travel time for an edge in seconds, including traffic,
/// but ignoring alpha/beta penalties.
fn edge_travel_time(edge: &Edge) -> f64 {
    if edge.closed {
        f64::INFINITY
    } else {
        (edge.length_m / edge.speed_mps) * edge.traffic_multiplier
    }
}

/// Total travel time (seconds) for a path, ignoring alpha/beta penalties.
fn path_travel_time(graph: &Graph, path: &[usize]) -> f64 {
    let mut total = 0.0;

    for window in path.windows(2) {
        let u = window[0];
        let v = window[1];

        let edge = graph.adjacency[u]
            .iter()
            .find(|e| e.to == v)
            .unwrap_or_else(|| {
                panic!(
                    "No edge from {} ({}) to {} ({})",
                    u,
                    graph.nodes[u].name,
                    v,
                    graph.nodes[v].name
                )
            });

        let t = edge_travel_time(edge);
        if !t.is_finite() {
            return f64::INFINITY;
        }
        total += t;
    }

    total
}

struct RoutingApp {
    graph: Graph,
    alpha: f64,
    beta: f64,
    start: usize,
    goal: usize,
    current_path: Vec<usize>,
    current_cost: Option<f64>,
    current_travel_time: Option<f64>,
}

impl RoutingApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let graph = build_toy_graph();

        let mut app = Self {
            graph,
            alpha: 5.0,
            beta: 3.0,
            start: 0, // A
            goal: 2,  // C
            current_path: Vec::new(),
            current_cost: None,
            current_travel_time: None,
        };

        app.recompute_path();
        app
    }

    fn recompute_path(&mut self) {
        if let Some((total_cost, path)) =
            dijkstra(&self.graph, self.start, self.goal, self.alpha, self.beta)
        {
            self.current_travel_time = Some(path_travel_time(&self.graph, &path));
            self.current_cost = Some(total_cost);
            self.current_path = path;
        } else {
            self.current_travel_time = None;
            self.current_cost = None;
            self.current_path.clear();
        }
    }
}


impl eframe::App for RoutingApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Routing playground");

            let mut need_recompute = false;

            // --- alpha / beta sliders ---
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::Slider::new(&mut self.alpha, 0.0..=100.0)
                        .text("alpha (sec per light)")
                );
                if r.changed() {
                    need_recompute = true;
                }

                let r = ui.add(
                    egui::Slider::new(&mut self.beta, 0.0..=100.0)
                        .text("beta (road-type penalty)")
                );
                if r.changed() {
                    need_recompute = true;
                }
            });

            // --- start / goal selectors ---
            ui.horizontal(|ui| {
                // Start
                ui.label("Start:");
                let mut new_start = self.start;
                egui::ComboBox::from_id_source("start_combo")
                    .selected_text(self.graph.nodes[new_start].name)
                    .show_ui(ui, |ui| {
                        for (idx, node) in self.graph.nodes.iter().enumerate() {
                            ui.selectable_value(&mut new_start, idx, node.name);
                        }
                    });
                if new_start != self.start {
                    self.start = new_start;
                    need_recompute = true;
                }

                // Goal
                ui.label("Goal:");
                let mut new_goal = self.goal;
                egui::ComboBox::from_id_source("goal_combo")
                    .selected_text(self.graph.nodes[new_goal].name)
                    .show_ui(ui, |ui| {
                        for (idx, node) in self.graph.nodes.iter().enumerate() {
                            ui.selectable_value(&mut new_goal, idx, node.name);
                        }
                    });
                if new_goal != self.goal {
                    self.goal = new_goal;
                    need_recompute = true;
                }
            });

            if need_recompute {
                self.recompute_path();
            }

            ui.separator();

            // Graph view
            draw_graph(ui, &self.graph, &self.current_path);

            // Show metrics for the current path
            if let (Some(cost), Some(time_s)) =
                (self.current_cost, self.current_travel_time)
            {
                if time_s.is_finite() && !self.current_path.is_empty() {
                    let minutes = (time_s / 60.0).floor() as u32;
                    let seconds = (time_s % 60.0).round() as u32;
                    ui.label(format!(
                        "Route cost: {:.1} (time + penalties), estimated travel time: {} min {} s",
                        cost, minutes, seconds
                    ));
                } else {
                    ui.label("No valid route (all roads closed?)");
                }
            } else {
                ui.label("No valid route (all roads closed?)");
            }

            ui.separator();
            ui.heading("Road controls");

            ui.separator();
            ui.heading("Road controls");

            // --- per-road controls (same as before) ---
            let mut edges_changed = false;

            for (from, edges) in self.graph.adjacency.iter_mut().enumerate() {
                let from_name = self.graph.nodes[from].name;
                for edge in edges.iter_mut() {
                    let to_name = self.graph.nodes[edge.to].name;

                    ui.horizontal(|ui| {
                        ui.label(format!("{from_name} → {to_name}"));

                        if ui.checkbox(&mut edge.closed, "closed").changed() {
                            edges_changed = true;
                        }

                        if ui
                            .add(
                                egui::Slider::new(&mut edge.traffic_multiplier, 0.5..=3.0)
                                    .text("traffic x"),
                            )
                            .changed()
                        {
                            edges_changed = true;
                        }
                    });
                }
            }

            if edges_changed {
                self.recompute_path();
            }
        });
    }
}


fn draw_graph(ui: &mut egui::Ui, graph: &Graph, path: &[usize]) {
    use egui::{Color32, Pos2, Stroke, Vec2};

    // Allocate a square-ish area to draw into.
    let size = Vec2::new(400.0, 400.0);
    let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Compute bounds of node coordinates
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for node in &graph.nodes {
        min_x = min_x.min(node.x);
        max_x = max_x.max(node.x);
        min_y = min_y.min(node.y);
        max_y = max_y.max(node.y);
    }

    // Avoid division by zero
    let width = (max_x - min_x).max(1.0);
    let height = (max_y - min_y).max(1.0);

    // map world (x,y) -> screen Pos2
    let to_screen = |x: f64, y: f64| -> Pos2 {
        let nx = (x - min_x) / width;   // 0..1
        let ny = (y - min_y) / height;  // 0..1

        let margin = 20.0_f32; // pixels inside the rect
        let inner_width  = rect.width()  - 2.0 * margin;
        let inner_height = rect.height() - 2.0 * margin;

        let sx = rect.left() + margin + nx as f32 * inner_width;
        // Invert Y so higher y is higher on screen
        let sy = rect.bottom() - margin - ny as f32 * inner_height;

        Pos2::new(sx, sy)
    };
    
    // Set of edges that belong to the current path for highlighting
    let path_edges = path_edge_set(path);

    // Draw edges, undirected only once per pair
    for (from, edges) in graph.adjacency.iter().enumerate() {
        for edge in edges {
            let to = edge.to;
            if from >= to {
                continue;
            }

            let key = if from < to { (from, to) } else { (to, from) };
            let on_path = path_edges.contains(&key);

            let p1 = to_screen(graph.nodes[from].x, graph.nodes[from].y);
            let p2 = to_screen(graph.nodes[to].x, graph.nodes[to].y);

            let stroke = if edge.closed {
                // closed road: dark gray
                Stroke::new(2.0, Color32::DARK_GRAY)
            } else if on_path {
                // current shortest path: thick red
                Stroke::new(4.0, Color32::RED)
            } else {
                // normal road: thickness indicates traffic
                let width = 1.0 + ((edge.traffic_multiplier - 1.0) as f32).clamp(0.0, 3.0);
                Stroke::new(width, Color32::LIGHT_GRAY)
            };

            painter.line_segment([p1, p2], stroke);
        }
    }

    // Draw nodes on top
    for node in &graph.nodes {
        let pos = to_screen(node.x, node.y);
        painter.circle_filled(pos, 10.0, Color32::WHITE);
        painter.circle_stroke(pos, 10.0, Stroke::new(1.0, Color32::BLACK));

        painter.text(
            pos,
            egui::Align2::CENTER_CENTER,
            node.name,
            egui::FontId::proportional(16.0),
            Color32::BLACK,
        );
    }
}


fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();

    eframe::run_native(
        "Routing playground",
        options,
        Box::new(|cc| Ok(Box::new(RoutingApp::new(cc)) as Box<dyn eframe::App>)),
    )
}