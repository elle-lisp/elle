// audited: 2026-12-30
//! One value stored into two cells: each store counts, so neither cell refuses the other the model.
//!
//! docs/impl/region/bindings.md

use super::*;

/// `v` goes into `last` on every pass, and into `kept` on some or none. Both
/// cells take the model.
///
/// The counter-factual reads each cell as a second holder of what the other
/// stores and refuses both. One release then serves a region minted per pass,
/// so every value but one strands, even when the store into `kept` never runs.
#[test]
fn reassign_gate_counts_a_value_two_cells_store() {
    let (hir, _, info) = pipeline(
        "(def @h (fn (n)\n\
           (begin (var kept nil)\n\
                  (var last nil)\n\
                  (var i 0)\n\
                  (while (%lt i n)\n\
                    (let [v (array i 7)]\n\
                      (assign last v)\n\
                      (assign i (%add i 1))\n\
                      (if (%lt 100 i) (assign kept v) nil)))\n\
                  kept)))\n\
         (h 3)",
    );
    let mut cells = 0;
    for (site, b) in find_reassign_sites(&hir) {
        let stores_heap = info
            .binding_source_regions
            .get(&b)
            .is_some_and(|rs| !rs.is_empty());
        if !stores_heap {
            continue;
        }
        cells += 1;
        assert!(
            info.cell_containers.contains_key(&b),
            "{b:?} takes the container model: the other cell's store counts its \
             own reference",
        );
        assert!(
            info.drop_on_overwrite_sites.contains(&site),
            "the store at @{} releases the value it displaces",
            site.0
        );
    }
    assert_eq!(cells, 2, "precondition: two cells store the array");
}
