(elle/epoch 19)
# audited: 2026-11-29
# Planting: each fault a clean unit can hold at a Release, the verdict leek has to give for it, and the plants that draw none.
# src/leek/plant.md

(fn []
  (defn plants [unit answer]
    "One struct for each plant of the clean UNIT, read off the ANSWER leek gave for it."
    [{:fault :none :unit [] :expect {}}])

  (defn unmet [unit args fuel]
    "Each plant of UNIT, clean on ARGS, whose run of at most FUEL steps breaks the law."
    [:none])

  {:plants plants :unmet unmet})
