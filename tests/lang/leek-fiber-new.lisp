(elle/epoch 22)
; audited: 2026-12-02
; Leek's fiber/new raises at a first argument that is no closure and at a mask the host refuses, and stops at a closure of the host, a mask in a region, and a :deny.
; src/leek/natives.md
; src/leek/fibers.md
;
; The counter-factuals: a leek that handed fiber/new to the host would run a
; closure of the host outside leek, and would not stop at it. A leek that
; checked no first argument would make a fiber value over 7, and raise
; nothing. A leek that checked no mask would make a fiber value at nil and at
; :nonsense, and one that handed the host a mask in a region would raise the
; host's error there in place of the stop. A leek that ignored the third
; argument would run the fiber with no :deny, and stop nowhere.

(def {:array-of array-of
      :call-of call-of
      :closure-of closure-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-stop expect-stop
      :function function
      :leek leek
      :make-block make-block
      :native-of native-of
      :refusal-of refusal-of
      :ret ret
      :returning returning
      :stop-of stop-of
      :value-of value-of} ((import "./leek/helpers")))
(def {:emits-then-returns emits-then-returns} ((import "./leek/fibers")))

(defn stopped [unit]
  "The error leek raises on UNIT."
  (refusal-of (fn [] (leek unit))))

(defn making [value &named mask]
  "The instructions of a fiber/new of the instruction VALUE, into 3, with the
   mask :yield, or the instruction MASK into 1."
  [value (if (nil? mask) (const-of 1 :yield) mask) (native-of 2 "fiber/new")
   (call-of 3 2 [0 1])])

(expect-stop (stop-of (making (value-of 0 (fn [] 1))) 3) :no-rule :call [nil 3]
             "fiber/new" "a fiber/new of a closure of the host")
(expect-raise (returning (making (const-of 0 7)) 3) [nil 3]
              "a fiber/new of a value that is no closure")

(defn masked [mask]
  "A unit whose fiber/new over closure 0 takes the mask the instruction MASK
   writes into 1."
  (concat (returning (making (closure-of 0 0 []) :mask mask) 3)
          [emits-then-returns]))

(expect-raise (masked (const-of 1 nil)) [nil 3] "a mask of nil")
(expect-raise (masked (const-of 1 :nonsense)) [nil 3]
              "a mask that the registry does not hold")
(expect-stop (stopped (masked (array-of 1 []))) :no-rule :call [nil 3]
             "fiber/new" "a mask that points to a region")
(expect-stop (stopped [(function [(make-block 0
                                    [(closure-of 0 0 [])  ; 0
                                     (const-of 1 :yield)  ; 1
                                     (native-of 2 "fiber/new")  ; 2
                                     (call-of 3 2 [0 1 1])]  ; 3
                                    (ret 3))]) emits-then-returns]) :no-rule
             :call [nil 3] "fiber/new" "a fiber/new with a :deny")

(println "leek-fiber-new: ok")
