//! Prints the numbers of the probe, to be compared with those of the WebAssembly module.
fn main() {
    let started = std::time::Instant::now();
    let results = probe_cam::results();
    for (index, (name, value)) in results.iter().enumerate() {
        println!("{index} {name} {value:?}");
    }
    println!("# elapsed_ms {}", started.elapsed().as_millis());
}
