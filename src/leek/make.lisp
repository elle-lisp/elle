(elle/epoch 19)
# audited: 2026-11-29
# Leek's rule of each kind that makes a region: a mutable array, a pair, a closure and a cell.
# src/leek/overview.md

(fn []
  (def {:alloc alloc :alloc-closure alloc-closure} ((import "./heap")))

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

  {:make-array-mut make-array-mut
   :list make-pair
   :make-closure make-closure
   :make-capture-cell make-cell})
