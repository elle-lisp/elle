(elle/epoch 20)
# audited: 2026-11-30
# Leek's rule of each kind whose result is an immediate: a constant, an operation, an identity, a type, a length and a Has.
# src/leek/rules.md

(fn []
  (def {:pointer? pointer?
        :shape-of shape-of
        :items-of items-of
        :host-of host-of} ((import "./heap")))
  (def {:hosting hosting} ((import "./copy")))

  (defn count-items [s]
    "Write the number of elements of the array the step S's :src points to."
    (s:write (length (items-of s:heap (s:shaped :src |:array :array-mut|)))))

  # The host's intrinsic for each :op of each kind. A kind takes no :op of
  # another kind, so each kind has a table of its own.
  (def operations
    {:bin-op {:add %add
              :sub %sub
              :mul %mul
              :div %div
              :rem %rem
              :bit-and %bit-and
              :bit-or %bit-or
              :bit-xor %bit-xor
              :shl %shl
              :shr %shr}
     :unary-op {:neg %sub :not %not :bit-not %bit-not}
     :convert {:int-to-float %float :float-to-int %int}
     :compare {:eq %eq :ne %ne :lt %lt :le %le :gt %gt :ge %ge}})

  (defn ask [s f fields]
    "Write what the host function F gives for the registers FIELDS name at
     the step S, or raise the error F raises. F reads a pointer as the copy of
     its region, which leek makes before the guard, so a stop at an operand is
     no error of F."
    (def host (hosting s:heap @{} s:stop))
    (def operands (->array (map host (->array (map s:use fields)))))
    (def [ok? r] (protect (apply f operands)))
    (unless ok? (s:raise :host r))
    (s:write r))

  (defn operate [fields]
    "A rule that writes what the host's intrinsic for the step's :op gives for
     the registers FIELDS name."
    (fn [s]
      (def f (get (get operations s:kind) (get s:node :op)))
      (when (nil? f) (s:stop :bad-operand))
      (ask s f fields)))

  (defn identical [s]
    "Write whether the step S's :lhs and :rhs hold one immediate, or point to
     one region."
    (let [a (s:use :lhs)
          b (s:use :rhs)]
      (s:write (if (and (pointer? a) (pointer? b))
                 (= (get a 1) (get b 1))
                 (%identical? a b)))))

  # A host value of each shape that has a type. The host answers a question
  # about the type of a region for the witness of the region's shape, and a
  # leaf is its own witness.
  (def witnesses
    {:array []
     :array-mut @[]
     :pair (pair nil nil)
     :struct {}
     :struct-mut @{}
     :set ||
     :set-mut @||
     :closure (fn [] nil)
     :fiber (fiber/new (fn [] nil) :yield)})

  (defn witness [s v]
    "The host value that has the type of V at the step S: V itself where it is
     an immediate, or the witness of the shape it points to. A cell has none."
    (if (pointer? v)
      (let [shape (shape-of s:heap v)
            w (if (= :leaf shape) (host-of s:heap v) (get witnesses shape))]
        (when (nil? w) (s:stop :bad-operand))
        w)
      v))

  (defn of-type [ask]
    "A rule that writes what ASK answers for the type of the step's :src."
    (fn [s] (s:write (ask (witness s (s:use :src))))))

  (defn fixed [pred mut?]
    "A predicate that holds where PRED does, for a value mutable as MUT? says."
    (fn [x] (and (pred x) (= mut? (mutable? x)))))

  (def type-checks
    {:is-nil %nil?
     :is-empty %empty?
     :is-bool %bool?
     :is-int %int?
     :is-float %float?
     :is-string %string?
     :is-keyword %keyword?
     :is-symbol-check %symbol?
     :is-bytes %bytes?
     :is-box %box?
     :is-closure %closure?
     :is-fiber %fiber?
     :is-pair %pair?
     :is-array (fixed %array? false)
     :is-array-mut (fixed %array? true)
     :is-struct (fixed %struct? false)
     :is-struct-mut (fixed %struct? true)
     :is-set (fixed %set? false)
     :is-set-mut (fixed %set? true)})

  # Applied as a value, the intrinsic checks its operands as it runs.
  (def host-has %has?)

  (defn count-array [s]
    "Write the number of elements of the array the step S's :src points to, or
     0 for a value that is no array."
    (def v (s:use :src))
    (s:write (if (array? (witness s v)) (length (items-of s:heap v)) 0)))

  (merge {:const (fn [s] (s:write (get s:node :value)))
          :length count-items
          :array-mut-len count-array
          :bin-op (operate [:lhs :rhs])
          :compare (operate [:lhs :rhs])
          :unary-op (operate [:src])
          :convert (operate [:src])
          :identical identical
          :type-of (of-type %type-of)
          :has (fn [s] (ask s host-has [:obj :key]))
          :check-signal-bound (fn [s]
                                (s:use :src)
                                nil)}
         (from-pairs (map (fn [[kind pred]] [kind (of-type pred)])
                          (pairs type-checks)))))
