(elle/epoch 22)
; audited: 2026-12-02
; Leek stops at a call under a :spec that lies: :bad-spec at each row of the check, and :no-rule where the :spec names a fiber.
; src/leek/natives.md
;
; The counter-factuals: a leek that trusted each :spec would stop at no call
; of `lies`, and would stop `(list)` with :no-rule. A check that knew a copy
; by its contents would take the slice for its argument, and would see no
; item lost where an equal one replaced it. A check that took a copy for a new
; value would pass the head of `a-pair` as a fresh result, and one that took
; an immediate for one would pass `(list)`. A check that read no item of a
; struct would pass a struct that holds a borrowed array. A check that held
; an immediate to the rows of a copy would stop a call of `fits`. A check
; whose walk stopped at a freed region would not find x below the freed p. A
; leek that read a crossing, a resumed parameter or a payload result as any
; other mode would run `%first` under each of `fibered`, and stop none of
; them.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :expect-stop expect-stop
      :function function
      :make-block make-block
      :move-of move-of
      :native-of native-of
      :pair-of pair-of
      :release release
      :ret ret
      :template-of template-of} ((import "./leek/helpers")))

(def natives (compile/primitives))
(def leek-over (import "../../src/leek/leek"))

(defn spec-of [params result &named rest mutable]
  "A :spec of the modes PARAMS and the kind RESULT, with the mode REST of
   each further argument, and a fresh result that is MUTABLE or not."
  {:params params :rest rest :result result :mutable (= true mutable)})

(defn lying [name spec]
  "A leek that reads SPEC as the :spec of the native NAME, and the :spec
   each other native declares."
  (get (leek-over (->array (map (fn [e]
                                  (if (= name (get e :name))
                                    (put e :spec spec)
                                    e)) natives))) :leek))

; A leek that reads the :spec each native declares. The case runner stands in
; for the leek of the helpers alone, so each run here goes through `stopped`.
(def honest (get (leek-over) :leek))

(defn stopped [run unit]
  "The error the leek RUN raises on UNIT, or {:error :none} where it raises
   none."
  (def [ok? e] (protect (run unit)))
  (if ok? {:error :none} e))

(defn calling [made name args]
  "A unit of the instructions MADE, then a call of the native NAME on the
   registers ARGS into the register 9, which the unit returns."
  [(function [(make-block 0
                          (concat made [(native-of 8 name) (call-of 9 8 args)])
                          (ret 9))])])

; p, region 1, is a pair whose head is x, region 0. x is immutable, so the
; copy of x differs from a fresh immutable result in nothing but its region.
(def a-pair [(template-of 0 [1 2]) (const-of 1 ()) (pair-of 2 0 1)])
; The modes of insert, with its index stored and its value borrowed.
(def index-stored [:returned [:stored [:param 0]] :borrowed])
; The modes of a native that stores its third argument into its first.
(def third-stored [:returned :borrowed [:stored [:param 0]]])

; What the call does, the native, the :spec that lies about it, the
; instructions before the call, and the registers of its arguments.
(def lies
  [["a new array under an immediate result" "array"
    (spec-of [] :immediate :rest :returned) [] []]
   ["a copy under a fresh result" "%first" (spec-of [:returned] :fresh) a-pair
    [2]]
   ["a mutable array under a fresh result that declares none" "@array"
    (spec-of [] :fresh :rest [:stored :result]) [] []]
   ["an immutable array under a fresh mutable result" "array"
    (spec-of [] :fresh :rest :returned :mutable true) [] []]
   ["a fresh result that holds a borrowed argument" "array"
    (spec-of [] :fresh :rest :borrowed) [(array-of 0 [])] [0]]
   ["a struct that holds a borrowed argument" "struct"
    (spec-of [] :fresh :rest :borrowed) [(const-of 0 :k) (array-of 1 [])] [0 1]]
   ["an itself result that is another argument" "%push-array-mut"
    (spec-of [:returned [:stored [:param 0]]] [:itself 1])
    [(array-of 0 []) (array-of 1 [])] [0 1]]
   ["an itself result that is an equal copy of its argument" "slice"
    (spec-of [:returned :borrowed :borrowed] [:itself 0])
    [(const-of 0 7) (array-of 1 [0]) (const-of 2 0) (const-of 3 1)] [1 2 3]]
   ["a new array under an alias" "array" (spec-of [] :alias :rest :returned) []
    []]
   ["an alias of a borrowed argument" "%first" (spec-of [:borrowed] :alias)
    a-pair [2]]
   ["an argument that changed with nothing stored into it" "%push-array-mut"
    (spec-of [:returned :borrowed] [:itself 0]) [(array-of 0 []) (const-of 1 7)]
    [0 1]]
   ["an item taken out of an argument" "remove"
    (spec-of [:returned [:stored [:param 0]]] [:itself 0])
    [(const-of 0 7) (array-of 1 [0]) (const-of 2 0)] [1 2]]
   ["an item replaced by one that holds an equal value" "%put-array-mut"
    (spec-of third-stored [:itself 0])
    [(array-of 0 []) (array-of 1 []) (array-of 2 [0]) (const-of 3 0)] [2 3 1]]
   ["an item gained that the stored parameter did not hand over" "insert"
    (spec-of index-stored [:itself 0])
    [(array-of 0 []) (const-of 1 0) (array-of 2 [])] [0 1 2]]])

(each [what name spec made args] in lies
  (let [unit (calling made name args)
        declares? (get (first (filter (fn [e] (= name (get e :name))) natives))
                       :spec)]
    (expect-stop (stopped (lying name spec) unit) :bad-spec
                 :call [nil (+ 1 (length made))] name what)
    (when declares?
      (assert (= {:error :none} (stopped honest unit))
              (string what ": the same call fits the declared :spec")))))

; A call that fits a :spec that lies, and its result: the lie alone stops
; nothing, and an immediate fits each row that names a copy.
(def fits
  [["an immediate held under a borrowed parameter" "array"
    (spec-of [] :fresh :rest :borrowed) [(const-of 0 7)] [0] [:heap 0]]
   ["an immediate head under a borrowed parameter" "%first"
    (spec-of [:borrowed] :alias)
    [(const-of 0 7) (const-of 1 ()) (pair-of 2 0 1)] [2] 7]
   ["an immediate gained beside the stored parameter" "insert"
    (spec-of index-stored [:itself 0])
    [(array-of 0 []) (const-of 1 0) (const-of 2 7)] [0 1 2] [:heap 0]]])

(each [what name spec made args result] in fits
  (assert (= result (get ((lying name spec) (calling made name args)) :result))
          what))

; A :spec that names a fiber, which leek runs by the natives of a fiber alone,
; on a call that fits each other row: %first answers the immediate head.
(def head-of [(const-of 0 7) (const-of 1 ()) (pair-of 2 0 1)])
(def fibered
  [["a crossing parameter" (spec-of [:crosses] :immediate)]
   ["a resumed parameter" (spec-of [:resumed] :immediate)]
   ["a payload result" (spec-of [:borrowed] [:payload 0])]])

(each [what spec] in fibered
  (expect-stop (stopped (lying "%first" spec) (calling head-of "%first" [2]))
               :no-rule :call [nil 4] "%first" what))

; list declares a fresh result, and answers the empty list for no argument.
(expect-stop (stopped honest (calling [] "list" [])) :bad-spec :call [nil 1]
             "list" "an immediate under a fresh result")

; The Release frees p, and x with it. The call reads p, which draws the
; verdict, and its result is still the copy of a region that p reaches.
(assert (= {:error :none}
           (stopped honest
                    (calling [(array-of 0 [])  ; 0  x, region 0
                              (const-of 1 ())  ; 1
                              (pair-of 2 0 1)  ; 2  p, region 1
                              (move-of 0 :into 2)  ; 3  p owns x
                              (release 2)] "%first" [2])))
        "an alias reached through a freed region")

(println "leek-check: ok")
