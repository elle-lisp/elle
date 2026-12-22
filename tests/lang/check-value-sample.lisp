(elle/epoch 22)
; audited: 2026-12-21
; std/check: the kinds, the depth and the sizes that a sample of `check:value` holds.
; docs/stdlib/check/data.md
;
; The counter-factual: a claim about every value of a sample passes a
; generator that makes nil alone. So each bound here is also a value the
; sample must reach: the full depth, the full size, both ends of an integer,
; a NaN.

(def check ((import "std/check")))
(include-file "check/helpers.lisp")

(def anything (check:value))
(def least-int (- (bit/shl 1 61)))

(defn typed [v]
  "The name of V's type, then V."
  [(type-of v) v])

(defn parts [v]
  "The values the container V holds, as an array, or nil when V is a leaf."
  (let [kind (type-of v)]
    (cond
      (contains? |:array :@array :list :set :@set| kind) (->array v)
      (contains? |:struct :@struct| kind) (->array (values v))
      nil)))

(defn levels [v]
  "How deep the containers of V nest."
  (let [ps (parts v)]
    (if ps
      (+ 1 (fold max 0 (map levels ps)))
      0)))

(defn within [v out]
  "Push V and every value inside it onto OUT."
  (push out v)
  (each p in (or (parts v) [])
    (within p out))
  out)

(defn flat [vs]
  "Each value of VS and every value inside it, as one array."
  (let [out @[]]
    (each v in vs
      (within v out))
    (freeze out)))

(defn kind? [names]
  "A predicate of a value whose type's name is in the set NAMES."
  (fn [v] (contains? names (type-of v))))

(defn mutable? [v]
  (string/starts-with? (string (type-of v)) "@"))

(let [all (check:sample anything :count 3000)
      inside (flat all)
      ints (filter int? inside)]
  (assert (= (apply set (map type-of all))
             |:nil :boolean :integer :float :string :keyword :bytes :symbol
              :@string :@bytes :array :list :struct :set :@array :@struct :@set|)
          "a sample holds each kind at its top level")
  (assert (hits? (map typed all) (typed ()))
          "it holds the empty list beside nil")
  (assert (all? (fn [n] (<= least-int n (- -1 least-int))) ints)
          "each integer is from -2^61 to 2^61 less one")
  (assert (and (hits? ints least-int) (hits? ints (- -1 least-int)))
          "and both ends are edges")
  (assert (all? (fn [s] (not (any? mutable? (->array s))))
                (filter (kind? |:set :@set|) inside))
          "no set holds a mutable member")
  (assert (all? (fn [s] (all? keyword? (->array (keys s))))
                (filter (kind? |:struct :@struct|) inside))
          "each key of a struct is a keyword"))

; A NaN is about one leaf in a thousand, and a sample of nested values holds
; few leaves past its first cases, so a sample of leaves alone looks for it.
(assert (any? (fn [v] (and (float? v) (nan? v)))
              (check:sample (check:value :depth 0) :count 10000))
        "a sample of leaves holds a NaN")

(defn size-of [v]
  "How many parts V holds, and 0 for a kind that holds none."
  (if ((kind? |:nil :boolean :integer :float :symbol|) v) 0 (length v)))

; A small :size keeps the early cases shallow, so each row samples 1000.
(each [depth size] in [[0 3] [1 0] [2 3] [3 1] [4 2]]
  (let [all (check:sample (check:value :depth depth :size size) :seed depth
                          :count 1000)
        inside (flat all)
        names (map (fn [k] (length (string k))) (filter keyword? inside))
        sized (filter (fn [v] (not (keyword? v))) inside)]
    (assert (= depth (fold max 0 (map levels all)))
            (string ":depth " depth ": a sample nests that deep and no deeper"))
    (assert (= size (fold max 0 (map size-of sized)))
            (string ":size " size ": a sample holds that many and no more"))
    (assert (= [1 (max 1 size)] [(fold min 9 names) (fold max 0 names)])
            (string ":size " size ": a keyword holds 1 to that many letters"))))

(println "check-value-sample: all tests passed")
