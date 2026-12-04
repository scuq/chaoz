//! Fractional order keys for siblings (ADR-004).
//!
//! A key is an integer part and a fraction part, in base-62 digits (port of
//! rocicorp/fractional-indexing). The first character gives the length of the integer part,
//! so that a key at the start or at the end grows by one character only every few thousand
//! inserts. The fraction part does not end in '0'. A new key between two neighbours changes
//! no other key.

use crate::{Error, Result};

const DIG: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const ZERO: u8 = b'0';
const LAST: u8 = b'z';
/// The smallest integer part. No key can come before a key with this integer part and no fraction.
const SMALLEST: &[u8] = b"A00000000000000000000000000";

fn bad(m: &'static str) -> Error {
    Error::Position(m)
}

fn digit(c: u8) -> Result<usize> {
    DIG.iter().position(|&d| d == c).ok_or(bad("an order key has a character that is not a base-62 digit"))
}

fn int_len(head: u8) -> Result<usize> {
    match head {
        b'a'..=b'z' => Ok((head - b'a') as usize + 2),
        b'A'..=b'Z' => Ok((b'Z' - head) as usize + 2),
        _ => Err(bad("an order key has an incorrect first character")),
    }
}

fn split(key: &[u8]) -> Result<(&[u8], &[u8])> {
    let head = *key.first().ok_or(bad("an order key is empty"))?;
    let n = int_len(head)?;
    if n > key.len() {
        return Err(bad("an order key is shorter than its integer part"));
    }
    for &c in key {
        digit(c)?;
    }
    let (i, f) = key.split_at(n);
    if key == SMALLEST || f.last() == Some(&ZERO) {
        return Err(bad("an order key is not valid"));
    }
    Ok((i, f))
}

fn increment(x: &[u8]) -> Result<Option<Vec<u8>>> {
    let head = x[0];
    let mut digs = x[1..].to_vec();
    let mut carry = true;
    for d in digs.iter_mut().rev() {
        let v = digit(*d)? + 1;
        if v == DIG.len() {
            *d = ZERO;
        } else {
            *d = DIG[v];
            carry = false;
            break;
        }
    }
    if !carry {
        let mut r = vec![head];
        r.extend(digs);
        return Ok(Some(r));
    }
    if head == b'Z' {
        return Ok(Some(vec![b'a', ZERO]));
    }
    if head == b'z' {
        return Ok(None);
    }
    let h = head + 1;
    if h > b'a' {
        digs.push(ZERO);
    } else {
        digs.pop();
    }
    let mut r = vec![h];
    r.extend(digs);
    Ok(Some(r))
}

fn decrement(x: &[u8]) -> Result<Option<Vec<u8>>> {
    let head = x[0];
    let mut digs = x[1..].to_vec();
    let mut borrow = true;
    for d in digs.iter_mut().rev() {
        let v = digit(*d)?;
        if v == 0 {
            *d = LAST;
        } else {
            *d = DIG[v - 1];
            borrow = false;
            break;
        }
    }
    if !borrow {
        let mut r = vec![head];
        r.extend(digs);
        return Ok(Some(r));
    }
    if head == b'a' {
        return Ok(Some(vec![b'Z', LAST]));
    }
    if head == b'A' {
        return Ok(None);
    }
    let h = head - 1;
    if h < b'Z' {
        digs.push(LAST);
    } else {
        digs.pop();
    }
    let mut r = vec![h];
    r.extend(digs);
    Ok(Some(r))
}

/// A key strictly between `a` and `b`. `None` for `a` is the start, `None` for `b` is the end.
pub fn between(a: Option<&str>, b: Option<&str>) -> Result<String> {
    let k = between_bytes(a.map(str::as_bytes), b.map(str::as_bytes))?;
    Ok(String::from_utf8(k).expect("base-62 digits are ASCII"))
}

fn between_bytes(a: Option<&[u8]>, b: Option<&[u8]>) -> Result<Vec<u8>> {
    let pa = a.map(split).transpose()?;
    let pb = b.map(split).transpose()?;
    if let (Some(a), Some(b)) = (a, b)
        && a >= b
    {
        return Err(bad("the first order key is not smaller than the second"));
    }
    let cat = |i: &[u8], f: Vec<u8>| -> Vec<u8> {
        let mut r = i.to_vec();
        r.extend(f);
        r
    };
    match (pa, pb) {
        (None, None) => Ok(vec![b'a', ZERO]),
        (None, Some((ib, fb))) => {
            if ib == SMALLEST {
                return Ok(cat(ib, midpoint(&[], Some(fb))?));
            }
            if ib.len() < b.unwrap().len() {
                return Ok(ib.to_vec());
            }
            decrement(ib)?.ok_or(bad("no order key is possible before this key"))
        }
        (Some((ia, fa)), None) => match increment(ia)? {
            Some(i) => Ok(i),
            None => Ok(cat(ia, midpoint(fa, None)?)),
        },
        (Some((ia, fa)), Some((ib, fb))) => {
            if ia == ib {
                return Ok(cat(ia, midpoint(fa, Some(fb))?));
            }
            let i = increment(ia)?.ok_or(bad("no order key is possible after this key"))?;
            if i.as_slice() < b.unwrap() {
                return Ok(i);
            }
            Ok(cat(ia, midpoint(fa, None)?))
        }
    }
}

// A fraction strictly between the fractions a and b (None is the end).
fn midpoint(a: &[u8], b: Option<&[u8]>) -> Result<Vec<u8>> {
    if let Some(b) = b {
        let mut n = 0;
        while n < b.len() && *a.get(n).unwrap_or(&ZERO) == b[n] {
            n += 1;
        }
        if n > 0 {
            let mut r = b[..n].to_vec();
            let ar: &[u8] = if n <= a.len() { &a[n..] } else { &[] };
            r.extend(midpoint(ar, Some(&b[n..]))?);
            return Ok(r);
        }
    }
    let da = if a.is_empty() { 0 } else { digit(a[0])? };
    let db = match b {
        Some(b) => digit(b[0])?,
        None => DIG.len(),
    };
    if db - da > 1 {
        return Ok(vec![DIG[(da + db).div_ceil(2)]]);
    }
    if let Some(b) = b
        && b.len() > 1
    {
        return Ok(vec![b[0]]);
    }
    let mut r = vec![DIG[da]];
    let ar: &[u8] = if a.is_empty() { &[] } else { &a[1..] };
    r.extend(midpoint(ar, None)?);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_stay_in_order_and_short() {
        let mut keys = vec![between(None, None).unwrap()];
        let mut x: u64 = 1;
        for _ in 0..5_000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let i = (x >> 33) as usize % (keys.len() + 1);
            let a = if i == 0 { None } else { Some(keys[i - 1].as_str()) };
            let b = keys.get(i).map(String::as_str);
            let k = between(a, b).unwrap();
            assert!(a.is_none_or(|a| a < k.as_str()) && b.is_none_or(|b| k.as_str() < b));
            keys.insert(i, k);
        }
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert!(keys.iter().map(String::len).max().unwrap() < 40);
    }

    #[test]
    fn appending_and_prepending_grow_slowly() {
        let mut last: Option<String> = None;
        let mut first: Option<String> = None;
        for _ in 0..1_000_000 {
            let k = between(last.as_deref(), None).unwrap();
            assert!(last.as_deref().is_none_or(|l| l < k.as_str()));
            last = Some(k);
            let k = between(None, first.as_deref()).unwrap();
            assert!(first.as_deref().is_none_or(|f| k.as_str() < f));
            first = Some(k);
        }
        assert!(last.unwrap().len() <= 5);
        assert!(first.unwrap().len() <= 5);
    }

    #[test]
    fn incorrect_neighbours_are_refused() {
        assert!(between(Some("b"), Some("a")).is_err());
        assert!(between(Some("a"), Some("a")).is_err());
        assert!(between(Some("a00"), None).is_err());
        assert!(between(Some("b"), None).is_err());
        assert!(between(Some("a!"), None).is_err());
    }
}
