// The counterpart of Lookup.nuni: a `BTreeMap`, which is ordered as `Dict` is.
use std::collections::BTreeMap;

enum Problem {
    Missing(i64),
    Negative(i64),
}

fn find(key: i64, prices: &BTreeMap<i64, i64>) -> Result<i64, Problem> {
    match prices.get(&key) {
        None => Err(Problem::Missing(key)),
        Some(&price) if price < 0 => Err(Problem::Negative(price)),
        Some(&price) => Ok(price),
    }
}

fn total(prices: &BTreeMap<i64, i64>, key: i64, left: i64) -> Result<i64, Problem> {
    if left == 0 {
        return Ok(0);
    }
    let price = find(key, prices)?;
    let rest = total(prices, key + 7, left - 1)?;
    Ok((rest + price).rem_euclid(1000003))
}

fn main() {
    let price = |i: i64| if i % 97 == 0 { -i } else { i * 3 };
    let prices: BTreeMap<i64, i64> = (1..=1010).map(|i| (i, price(i))).collect();
    let (mut good, mut bad) = (0i64, 0i64);
    for n in (1..=400000i64).rev() {
        match total(&prices, n.rem_euclid(1000), 5) {
            Ok(sum) => good = (good + sum).rem_euclid(1000003),
            Err(Problem::Missing(key)) => bad += key,
            Err(Problem::Negative(price)) => bad -= price,
        }
    }
    println!("{}", good * 1000 + bad.rem_euclid(1000));
}
