(elle/epoch 20)
# audited: 2026-11-30
# Leek's rule of each kind that reads a struct by its keys: the value of a key, whether the struct holds it, and the rest without some keys.
# src/leek/rules.md

(fn []
  (def {:immediate? immediate?
        :shape-of shape-of
        :items-of items-of
        :host-of host-of
        :alloc alloc} ((import "./heap")))

  (defn name? [k]
    "Whether K is a key a unit may name: a keyword or a symbol."
    (or (keyword? k) (symbol? k)))

  (defn entries [s]
    "The entries of the struct the step S's :src points to, each a struct of
     its :key and its :value, or nil for a value that is no struct. A leaf's
     entry whose key or value is a heap value is :unheld, because no region
     holds that value."
    (def v (s:use :src))
    (def out @[])
    (match (shape-of s:heap v)
      :cell (s:stop :bad-operand)
      (or :struct :struct-mut)
        (let [items (items-of s:heap v)]
          (each i in (range (/ (length items) 2))
            (push out
                  {:key (get items (* 2 i)) :value (get items (+ 1 (* 2 i)))}))
          out)
      :leaf
        (let [h (host-of s:heap v)]
          (when (struct? h)
            (each [k x] in (pairs h)
              (push out
                    {:key k
                     :value x
                     :unheld (not (and (immediate? k) (immediate? x)))}))
            out))
      _ nil))

  (defn value-of [s e]
    "The value of the entry E, which the step S writes or keeps."
    (when (get e :unheld) (s:stop :no-rule))
    (get e :value))

  (defn entry [s]
    "The entry of the step S's :key in the struct its :src points to, or nil."
    (def k (get s:node :key))
    (unless (name? k) (s:stop :bad-operand))
    (find (fn [e] (= k (get e :key))) (or (entries s) [])))

  (defn get-or-nil [s]
    "Write the value of the step S's :key, or nil where the struct lacks it."
    (def e (entry s))
    (s:write (if (nil? e) nil (value-of s e))))

  (defn get-destructure [s]
    "Write the value of the step S's :key, and raise where the struct lacks it."
    (def e (entry s))
    (when (nil? e) (s:raise))
    (s:write (value-of s e)))

  (defn struct-rest [s]
    "Make a struct of each entry of the step S's :src whose key :exclude-keys
     does not name, each pointer kept. A value that is no struct gives a
     struct of no key."
    (def ks (get s:node :exclude-keys))
    (unless (and (array? ks) (all? name? ks)) (s:stop :bad-operand))
    (def items @[])
    (each e in (or (entries s) [])
      (unless (any? (fn [k] (= k (get e :key))) ks)
        (push items (get e :key))
        (push items (value-of s e))))
    (s:write (alloc s:heap :struct items s:at)))

  {:struct-get-or-nil get-or-nil
   :struct-get-destructure get-destructure
   :struct-has-key (fn [s] (s:write (not (nil? (entry s)))))
   :struct-rest struct-rest})
