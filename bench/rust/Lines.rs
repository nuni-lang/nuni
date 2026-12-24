fn main() {
    let text = "started\r\nready\n\nfinished\r\n".repeat(150_000);
    let lines: Vec<_> = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
    let normalized = lines.join("\n");
    println!("{} {}", lines.len(), normalized.chars().count());
}
