(elle/epoch 22)
; audited: 2026-12-14
; Leek's rule of each kind that makes a region: a mutable array, a pair, a closure, a cell, a slice, and the value of a template or a constant.
; src/leek/rules.md

(fn []
  (def {:immediate? immediate?
        :items-of items-of
        :alloc alloc
        :alloc-closure alloc-closure
        :alloc-leaf alloc-leaf
        :constant-of constant-of
        :give-outside give-outside} ((import "./heap")))

  (defn make-array-mut [s]
    "Make a mutable array of the step S's :elements."
    (s:write (alloc s:heap :array-mut (s:uses :elements) s:at)))

  (defn make-pair [s]
    "Make a pair of the step S's :head and :tail, read in that order."
    (let [h (s:use :head)
          t (s:use :tail)]
      (s:write (alloc s:heap :pair [h t] s:at))))

  (defn make-closure [s]
    "Make a closure of the function the step S names, over as many captures as
     that function takes."
    (def id (get s:node :closure-id))
    (def fun (get (get s:frame :funs) id))
    (def caps (s:uses :captures))
    (when (or (nil? fun) (not (= (length caps) (length (get fun :captures)))))
      (s:stop :bad-operand))
    (s:write (alloc-closure s:heap id caps s:at)))

  (defn make-cell [s]
    "Make a cell that holds the step S's :value, which it borrows."
    (s:write (alloc s:heap :cell [(s:use :value)] s:at)))

  (defn from-template [s t]
    "A pointer to a new region, made at the step S, that holds a copy of the
     template T: a leaf, an array of immediates, or one pair of two. Each leaf
     is a copy of its own, so no two regions hold one host value. A string
     whose copy is inline has no identity for a leaf to keep."
    (cond
      (immediate? t) (s:stop :bad-operand)
      (mutable? t) (s:stop :no-rule)
      (or (string? t) (bytes? t))
        (let [copy (freeze (thaw t))]
          (when (immediate? copy) (s:stop :no-rule))
          (alloc-leaf s:heap copy s:at))
      (and (array? t) (all? immediate? t)) (alloc s:heap :array t s:at)
      (and (pair? t) (immediate? (first t)) (immediate? (rest t)))
        (alloc s:heap :pair [(first t) (rest t)] s:at)
      true (s:stop :no-rule)))

  (defn value-const [s]
    "Write the step S's :value: an immediate or a closure of the host as it
     is, and any other heap value as the pointer to its constant's region.
     The first load of a constant makes that region, for the outside."
    (def v (get s:node :value))
    (s:write (if (or (immediate? v) (closure? v))
               v
               (or (constant-of s:heap v)
                   (give-outside s:heap v (from-template s v))))))

  (defn slice-from [s]
    "Make an array of the elements from the step S's :index on of the array
     its :src points to, each pointer kept. An index past the end reads none."
    (def items (items-of s:heap (s:shaped :src |:array|)))
    (unless (int? (get s:node :index)) (s:stop :bad-operand))
    (def n (length items))
    (def from (if (< (get s:node :index) n) (get s:node :index) n))
    (s:write (alloc s:heap :array (slice items from n) s:at)))

  {:make-array-mut make-array-mut
   :materialize-const (fn [s] (s:write (from-template s (get s:node :template))))
   :value-const value-const
   :array-slice-from slice-from
   :list make-pair
   :make-closure make-closure
   :make-capture-cell make-cell})
