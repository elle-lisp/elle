(elle/epoch 20)
# audited: 2026-11-30
# Planting: each fault a clean unit can hold at a Release, the verdict leek has to give for it, and the plants that draw none.
# src/leek/plant.md

(fn []
  (def {:leek leek} ((import "./leek")))
  (def {:layout layout} ((import "./frames")))
  (def {:points points} ((import "../../docs/spec/points.md")))

  (defn freed-at [answer]
    "A struct from each point that freed a region in the run of ANSWER to the
     regions it freed, in the order the run made them."
    (def by @{})
    (def regions (get answer :regions))
    (each n in (range (length regions))
      (let [at (get (get regions n) :freed)]
        (unless (nil? at)
          (unless (has? by at) (put by at @[]))
          (push (get by at) n))))
    by)

  (defn releases [unit]
    "Each Release of UNIT as a site: the indexes :f, :b and :i of its function,
     block and instruction, its block's :instrs, its function's :id, the point
     :start of its block, and the index :read of the last instruction before
     it in its block that reads its register, or nil."
    (def out @[])
    (each f in (range (length unit))
      (let [fun (get unit f)
            [_ starts] (layout fun)
            uses (seq->set (get (points fun) :use))
            blocks (get fun :blocks)]
        (each b in (range (length blocks))
          (let [instrs (get (get blocks b) :instrs)
                start (get starts (get (get blocks b) :label))]
            (each i in (range (length instrs))
              (when (= :release (get (get instrs i) :kind))
                (let [reg (get (get instrs i) :value)
                      reads (filter (fn [j] (has? uses [reg (+ start j)]))
                                    (->array (range i)))]
                  (push out
                        {:f f
                         :b b
                         :i i
                         :instrs instrs
                         :id (get fun :id)
                         :start start
                         :read (if (empty? reads) nil (last reads))}))))))))
    out)

  (defn planted [unit site instrs]
    "UNIT, with INSTRS as the instructions of the block of SITE."
    (def fun (get unit (get site :f)))
    (def blocks (get fun :blocks))
    (def block (put (get blocks (get site :b)) :instrs instrs))
    (put unit (get site :f) (put fun :blocks (put blocks (get site :b) block))))

  (defn plants-at [unit site regions]
    "The plants of UNIT at the Release of SITE, which freed REGIONS."
    (def instrs (get site :instrs))
    (def i (get site :i))
    (def j (get site :read))
    (def node (get instrs i))
    (def before (slice instrs 0 i))
    (def after (slice instrs (+ i 1) (length instrs)))
    (defn point [k]
      [(get site :id) (+ (get site :start) k)])
    (def deleted (planted unit site (concat before after)))
    (def doubled (planted unit site (concat before [node node] after)))
    (def out @[])
    (each r in regions
      (push out
            {:fault :deleted
             :unit deleted
             :expect {:verdict :unreached :region r}})
      (push out
            {:fault :doubled
             :unit doubled
             :expect {:verdict :twice
                      :at (point (+ i 1))
                      :region r
                      :freed (point i)}}))
    (unless (nil? j)
      (push out
            {:fault :early
             :unit (planted unit site
                            (concat (slice instrs 0 j) [node] (slice instrs j i)
                                    after))
             :expect {:verdict :stale :at (point (+ j 1)) :reg (get node :value)}}))
    out)

  (defn plants [unit answer]
    "One struct for each plant of the clean UNIT, read off the ANSWER leek gave
     for it: its :fault, the planted :unit, and the keys its verdict has to hold
     as :expect."
    (def freed (freed-at answer))
    (def out @[])
    (each site in (releases unit)
      (let [at [(get site :id) (+ (get site :start) (get site :i))]]
        (when (has? freed at)
          (each plant in (plants-at unit site (get freed at))
            (push out plant)))))
    (freeze out))

  (defn fits? [verdict expect]
    "Whether VERDICT holds every key of EXPECT."
    (all? (fn [k] (= (get verdict k) (get expect k))) (keys expect)))

  (defn met? [plant got]
    "Whether GOT, the answer of the run of PLANT's unit, meets the law: a
     verdict holds every key of its :expect, or another step frees the region
     of a deleted free."
    (def expect (get plant :expect))
    (or (any? (fn [v] (fits? v expect)) (get got :verdicts))
        (and (= :deleted (get plant :fault))
             (not (nil? (get (get (get got :regions) (get expect :region))
                             :freed))))))

  (defn unmet [unit args fuel]
    "Each plant of UNIT, clean on ARGS, whose run of at most FUEL steps breaks
     the law, as `met?` says."
    (def answer (leek unit args))
    (unless (empty? (get answer :verdicts))
      (error {:error :leek
              :reason :not-clean
              :message "leek: a unit that draws a verdict holds no plant"}))
    (freeze (->array (filter (fn [plant]
                               (def [ok? got]
                                 (protect
                                   (leek (get plant :unit) args :fuel fuel)))
                               (not (and ok? (met? plant got))))
                             (plants unit answer)))))

  {:plants plants :unmet unmet})
