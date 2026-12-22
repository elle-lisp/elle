(elle/epoch 22)
; audited: 2026-12-21
;; The generator of a value of any kind: the leaf and the container that `recursive` nests.
;; docs/stdlib/check/data.md
;; docs/stdlib/check/arguments.md
;; docs/stdlib/check/overview.md
;;
;; Each kind is one generator of an array that `one-of` indexes, so the order
;; of an array here is the order of the choices. A mutable kind is the `thaw`
;; of its immutable twin, and draws as the twin does. Each kind goes back
;; from a value of its own type alone, so a value reflects to one kind.

(fn [&named errors gen data float text]
  (def symbols '[a b c x y z foo bar])

  ; An integer's range holds 2^62 integers, the most one draw can choose among.
  (def int-end (bit/shl 1 61))

  (defn thawed [g type]
    "A generator of the mutable twin of each value of G. TYPE is the type of
     that twin, and the one type it goes back from."
    (gen:map thaw g :from (fn [v] (when (= type (type-of v)) (freeze v)))))

  (defn name-of [size]
    "A generator of a keyword of 1 to SIZE letters, and of one letter when
     SIZE is 0."
    (text:keyword (max 1 size)))

  (defn leaf-of [size]
    "A generator of a value that holds no other value. A string, bytes and a
     keyword hold at most SIZE parts."
    (let [strings (text:string size)
          octets (data:bytes size)]
      (gen:one-of [(gen:constant nil) (gen:bool)
                   (gen:int (- int-end) (- int-end 1)) (float:float) strings
                   (name-of size) octets (gen:element symbols)
                   (thawed strings :@string) (thawed octets :@bytes)])))

  (defn container-of [size]
    "A function of a generator, INNER, that answers a generator of a
     container of 0 to SIZE values of INNER. A struct draws each key before
     its value, and a set freezes each member."
    (fn [inner]
      (let [arrays (gen:array-of inner size)
            lists (gen:map (fn [xs] (apply list xs)) arrays
                           :from (fn [v] (when (list? v) [...v])))
            structs (gen:map from-pairs
                             (gen:array-of (gen:tuple (name-of size) inner) size)
                             :from (fn [v]
                                     (when (= :struct (type-of v))
                                       [...(map (fn [[k x]] [k x]) (pairs v))])))
            sets (gen:map (fn [xs] (apply set xs)) arrays
                          :from (fn [v] (when (= :set (type-of v)) (->array v))))]
        (gen:one-of [arrays lists structs sets (thawed arrays :@array)
                     (thawed structs :@struct) (thawed sets :@set)]))))

  (defn value [&named @depth @size leaf]
    "A generator of a value of any kind that holds data, nested at most DEPTH
     levels, with at most SIZE parts in each container. DEPTH is 2 and SIZE
     is 3 by default. LEAF, when given, replaces the generator of a leaf."
    (default depth 2)
    (default size 3)
    (errors:expect-count "value" ":depth" depth)
    (errors:expect-count "value" ":size" size)
    (unless (nil? leaf) (errors:expect-fn "value" ":leaf" leaf))
    (data:recursive (or leaf (leaf-of size)) (container-of size) depth))

  {:value value})
