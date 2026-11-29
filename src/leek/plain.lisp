(elle/epoch 19)
# audited: 2026-11-29
# Leek's rule of each kind whose result is an immediate: a constant, a native, and a length.
# src/leek/overview.md

(fn []
  (def {:items-of items-of} ((import "./heap")))

  (defn value-const [s]
    "Write the step S's :value, which has to be a native."
    (unless (native-fn? (get s:node :value)) (s:stop :bad-operand))
    (s:write (get s:node :value)))

  (defn count-items [s]
    "Write the number of elements of the array the step S's :src points to."
    (s:write (length (items-of s:heap (s:shaped :src |:array :array-mut|)))))

  {:const (fn [s] (s:write (get s:node :value)))
   :value-const value-const
   :length count-items})
