(elle/epoch 19)
# audited: 2026-11-29
# The rule of each instruction kind leek runs, over the frame leek.lisp hands it.
# src/leek/overview.md

(fn []
  (def {:shape-of shape-of
        :items-of items-of
        :alloc alloc
        :alloc-closure alloc-closure
        :function-of function-of
        :check-held check-held
        :store store
        :move-into move-into
        :move-out move-out
        :free free} ((import "./heap")))

  (defn refuse [reason kind at &named native]
    "Stop leek at AT: REASON says why KIND has no meaning there, and NATIVE names a Call's native."
    (error {:error :leek
            :reason reason
            :kind kind
            :at at
            :native native
            :message (string "leek: " reason " at " kind
                             (if (nil? native) "" (string " of " native)))}))

  (def {:call call} ((import "./natives") refuse))

  (defn closure-of [frame kind at]
    "The closure FRAME runs, which KIND reads at AT; a frame with none has no capture and no self."
    (def k (get frame :closure))
    (when (nil? k) (refuse :no-rule kind at))
    k)

  (defn enter-or-call [frame node at]
    "Run the call NODE at AT on FRAME: the new frame where its callee points to
     a closure, or nil once the native it calls writes its result."
    (def heap (get frame :heap))
    (def kind (get node :kind))
    (defn use [r]
      ((get frame :read) r at))
    (def f (use (get node :func)))
    (cond
      (= :closure (shape-of heap f))
        (let [fun (get (get frame :funs) (function-of heap f))
              args (->array (map use (get node :args)))]
          (unless (= (length args) (get fun :params))
            (refuse :bad-operand kind at))
          {:fun fun :args args :closure f :tail (= kind :tail-call)})
      (native-fn? f) ((get frame :write) (get node :dst) (call frame node f at))
      true (refuse :no-rule kind at)))

  (defn step [frame node at]
    "Run the instruction NODE at the point AT on FRAME: nil, or for a call that
     enters a closure, the :fun, :args and :closure of the new frame and whether
     it is a :tail call."
    (def heap (get frame :heap))
    (def kind (get node :kind))
    (def @enter nil)
    (defn g [k]
      (get node k))
    (defn use [r]
      ((get frame :read) r at))
    (defn write [v]
      ((get frame :write) (g :dst) v))
    (defn shaped [r shapes]
      "The value the register R holds, read at AT, which points to a value of one of SHAPES."
      (def v (use (g r)))
      (unless (has? shapes (shape-of heap v)) (refuse :bad-operand kind at))
      v)
    (match kind
      :param
        (write (get (get frame :args) (g :index)))
      :const (write (g :value))
      :value-const
        (if (native-fn? (g :value))
          (write (g :value))
          (refuse :bad-operand kind at))
      :make-array-mut
        (write (alloc heap :array-mut (->array (map use (g :elements))) at))
      :list
        (let [h (use (g :head))
              t (use (g :tail))]
          (write (alloc heap :pair [h t] at)))
      :make-closure
        (let [fun (get (get frame :funs) (g :closure-id))
              caps (->array (map use (g :captures)))]
          (when (or (nil? fun)
                    (not (= (length caps) (length (get fun :captures)))))
            (refuse :bad-operand kind at))
          (write (alloc-closure heap (g :closure-id) caps at)))
      :load-capture-raw
        (let [k (closure-of frame kind at)]
          (unless (< (g :index) (length (get (get frame :fun) :captures)))
            (refuse :no-rule kind at))
          (check-held heap k at)
          (write (get (items-of heap k) (g :index))))
      :load-self (write (closure-of frame kind at))
      :first
        (write (get (items-of heap (shaped :pair |:pair|)) 0))
      :rest
        (write (get (items-of heap (shaped :pair |:pair|)) 1))
      :length
        (write (length (items-of heap (shaped :src |:array :array-mut|))))
      :pop
        (let [m (shaped :src |:array-mut|)
              xs (items-of heap m)]
          (when (empty? xs) (refuse :bad-operand kind at))
          (store heap m (slice xs 0 (- (length xs) 1)))
          (write (last xs)))
      :move
        (let [v (use (g :value))]
          (unless (if (has? node :into)
                    (move-into heap v (use (g :into)))
                    (move-out heap v))
            (refuse :bad-operand kind at)))
      (or :call :tail-call) (assign enter (enter-or-call frame node at))
      :release
        (free heap ((get frame :peek) (g :value)) at)
      _ (refuse :no-rule kind at))
    enter)

  {:step step :refuse refuse})
