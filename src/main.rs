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
        let adjacency = vec![Vec::new(); nodes.len()];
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
            
        }
    }
}

fn main() {
    println!("Hello, world!");
}
