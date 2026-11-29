(elle/epoch 19)
# audited: 2026-11-29
# The rule of each instruction kind leek runs, over the frame leek.lisp hands it.
# src/leek/overview.md

(fn []
  (def {:shape-of shape-of :items-of items-of :alloc alloc :free free}
    ((import "./heap")))

  (defn refuse [reason kind at]
    "Stop leek at AT: KIND has no rule, or REASON names what its operand lacks."
    (error {:error :leek
            :reason reason
            :kind kind
            :at at
            :message (string "leek: " reason " at " kind)}))

  (defn step [frame node at]
    "Run the instruction NODE at the point AT on FRAME: its :read, :peek, :write, :heap and :args."
    (def heap (get frame :heap))
    (def kind (get node :kind))
    (defn g [k]
      (get node k))
    (defn use [r]
      ((get frame :read) r at))
    (defn write [v]
      ((get frame :write) (g :dst) v))
    (defn shaped [r shape]
      "The value the register R holds, read at AT, which points to a value of SHAPE."
      (def v (use (g r)))
      (unless (= shape (shape-of heap v)) (refuse :bad-operand kind at))
      v)
    (match kind
      :param
        (write (get (get frame :args) (g :index)))
      :const (write (g :value))
      :make-array-mut
        (write (alloc heap :array (->array (map use (g :elements))) at))
      :list
        (let [h (use (g :head))
              t (use (g :tail))]
          (write (alloc heap :pair [h t] at)))
      :first
        (write (get (items-of heap (shaped :pair :pair)) 0))
      :rest
        (write (get (items-of heap (shaped :pair :pair)) 1))
      :length
        (write (length (items-of heap (shaped :src :array))))
      :release
        (free heap ((get frame :peek) (g :value)) at)
      _ (refuse :no-rule kind at)))

  {:step step :refuse refuse})
