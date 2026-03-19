use std::collections::HashSet;

pub fn sort_set<T, S>(set: &HashSet<T>, key: fn(&T) -> S) -> Vec<T>
where
    T: Clone,
    S: Ord,
{
    let mut list: Vec<T> = set.iter().cloned().collect();
    list.sort_by_key(key);
    list
}
