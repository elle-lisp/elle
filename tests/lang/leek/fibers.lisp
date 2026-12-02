(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that run a fiber, the bodies they run, and the builders of both: each unit draws no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :closure-of closure-of
        :const-of const-of
        :emit-of emit-of
        :function function
        :kind-of kind-of
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :param-of param-of
        :pop-of pop-of
        :release release
        :ret ret} ((import "./helpers")))

  (defn spawning [instrs r &named mask]
    "A unit whose entry function makes a fiber value over closure 0 with the
   mask :yield, or MASK, then runs INSTRS and returns the register R. The
   first six steps write k into 0, f into 3 and fiber/resume into 4."
    (function [(make-block 0
                           (concat [(closure-of 0 0 [])  ; 0  k, region 0
                                    (const-of 1 (if (nil? mask) :yield mask))  ; 1
                                    (native-of 2 "fiber/new")  ; 2
                                    (call-of 3 2 [0 1])  ; 3  f, region 1
                                    (move-of 0 :into 3)  ; 4  f owns k
                                    (native-of 4 "fiber/resume")]  ; 5
                                   instrs) (ret r))]))

  (defn body [blocks &named params]
    "Closure 0 of a unit, over BLOCKS, with PARAMS parameters or none."
    (function blocks :id 0 :params (if (nil? params) 0 params) :captures []))

  ; Emits 1, then returns the value its resume hands it.
  (def emits-then-returns
    (body [(make-block 0 [(const-of 0 1)] (emit-of 0 1))
           (make-block 1 [] (ret 1) :params [1])]))

  ; Returns the value of its one parameter.
  (def takes-one (body [(make-block 0 [(param-of 0 0)] (ret 0))] :params 1))

  ; Makes x, region 2, and emits it.
  (def gives-new
    (body [(make-block 0 [(array-of 0 [])] (emit-of 0 1))
           (make-block 1 [] (ret 1) :params [1])]))

  ; Releases the value of its one parameter.
  (def frees-arg
    (body [(make-block 0 [(param-of 0 0) (release 0) (const-of 1 nil)] (ret 1))]
          :params 1))

  ; Makes x, region 2, and releases it before it returns.
  (def tidies
    (body [(make-block 0 [(array-of 0 []) (release 0) (const-of 1 nil)] (ret 1))]))

  ; Makes x, region 2, emits 7 while a register holds x, and releases x once
  ; resumed.
  (def parks
    (body [(make-block 0 [(array-of 0 []) (const-of 1 7)] (emit-of 1 1))
           (make-block 1 [(release 0)] (ret 2) :params [2])]))

  ; Makes x, region 2, releases it, and emits 7 while a register still points
  ; to x.
  (def frees-then-parks
    (body [(make-block 0 [(array-of 0 []) (release 0) (const-of 1 7)]
                       (emit-of 1 1)) (make-block 1 [] (ret 2) :params [2])]))

  (defn staged [n reader]
    "A unit that resumes a fiber over `emits-then-returns` N times, each with
   41, then reads it with the native READER, or answers the last resume where
   READER is nil. The resumes stand at steps 7 on."
    (def resumes
      (->array (map (fn [i] (call-of (+ 6 i) 4 [3 5])) (range 1 (+ n 1)))))
    (def reads
      (if (nil? reader)
        []
        [(native-of 20 reader) (call-of 21 20 [3])]))
    [(spawning (concat [(const-of 5 41)] resumes reads [(release 3)])
               (if (nil? reader) (+ 6 n) 21)) emits-then-returns])

  (def first-param
    [(spawning [(const-of 5 5)  ; 6
                (call-of 6 4 [3 5])  ; 7  the body returns 5
                (release 3)]  ; 8
               6) takes-one])

  ; x moves into f before the resume, so the child owns x and frees it, and the
  ; free of f passes over x.
  (def handed
    [(spawning [(array-of 5 [])  ; 6  x, region 2
                (move-of 5 :into 3)  ; 7  f owns x
                (call-of 6 4 [3 5])  ; 8  the body frees x
                (release 3)]  ; 9  frees f and k
               6) frees-arg])

  (def tidy
    [(spawning [(call-of 5 4 [3])  ; 6
                (release 3)]  ; 7
               5) tidies])

  ; The parked child holds x, and the free of f frees x with it.
  (def abandoned-twin
    [(spawning [(call-of 5 4 [3])  ; 6  the child parks
                (release 3)]  ; 7  frees k, f and x
               5) parks])

  ; A sweep while the child is parked reaches x through f.
  (def parked
    [(spawning [(call-of 5 4 [3])  ; 6  the child parks, holding x
                (array-of 6 [])  ; 7  y, region 3
                (release 6)  ; 8
                (const-of 6 nil)  ; 9  the register lets go of y, so leek sweeps
                (call-of 7 4 [3])  ; 10  the child frees x
                (release 3)]  ; 11
               5) parks])

  ; The parent takes the payload out of f, so the free of f leaves x.
  (def taken
    [(spawning [(call-of 5 4 [3])  ; 6  r is x
                (move-of 5)  ; 7  the fiber owns x
                (native-of 6 "fiber/value")  ; 8
                (call-of 7 6 [3])  ; 9  f holds no payload
                (release 3)  ; 10  frees f and k
                (length-of 8 5)  ; 11  reads x
                (release 5)]  ; 12
               7) gives-new])

  ; A read of f reaches no register of the child, which still points to x.
  (def released-inside
    [(spawning [(call-of 5 4 [3])  ; 6
                (native-of 6 "fiber/status")  ; 7
                (call-of 7 6 [3])  ; 8  reads f
                (release 3)]  ; 9
               7) frees-then-parks])

  (defn typed [kind]
    "A unit that applies the KIND of type to its fiber value."
    [(spawning [(kind-of kind 5 3) (release 3)] 5) emits-then-returns])

  ; Pops x, region 2, which is empty, so the Pop raises and its error value is
  ; region 3. Frees x once resumed, and returns what the resume handed the Pop.
  (def pops-empty
    (body [(make-block 0 [(array-of 0 []) (pop-of 1 0) (release 0)] (ret 1))]))

  ; Pushes onto a, region 2, which is not mutable, so %push-array-mut raises
  ; with the host's error, region 3. Frees a once resumed.
  (def pushes-frozen
    (body [(make-block 0
                       [(native-of 0 "array")  ; 0
                        (call-of 1 0 [])  ; 1  a
                        (const-of 2 1)  ; 2
                        (native-of 3 "%push-array-mut")  ; 3
                        (call-of 4 3 [1 2])  ; 4
                        (release 1)]  ; 5
                       (ret 4))]))

  ; Reads the payload of 7, which is no fiber value, so fiber/value raises.
  (def reads-no-fiber
    (body [(make-block 0
                       [(const-of 0 7) (native-of 1 "fiber/value")
                        (call-of 2 1 [0])] (ret 2))]))

  (defn raising [instrs r &named mask over]
    "A unit whose child runs the body OVER, or `pops-empty`, with the mask
   :error, or MASK. The entry function resumes the child into 5, runs INSTRS
   from step 7 on, frees f, and returns the register R."
    [(spawning (concat [(call-of 5 4 [3])] instrs [(release 3)]) r
               :mask (if (nil? mask) :error mask))
     (if (nil? over) pops-empty over)])

  ; The first resume parks the child at its raise, and the second hands the Pop
  ; 9. The free of f frees the error value, which the child owns.
  (def recovers (raising [(const-of 6 9) (call-of 7 4 [3 6])] 7))
  {:abandoned-twin abandoned-twin
   :body body
   :emits-then-returns emits-then-returns
   :first-param first-param
   :frees-arg frees-arg
   :gives-new gives-new
   :handed handed
   :parked parked
   :parks parks
   :pushes-frozen pushes-frozen
   :raising raising
   :reads-no-fiber reads-no-fiber
   :recovers recovers
   :released-inside released-inside
   :spawning spawning
   :staged staged
   :taken taken
   :tidy tidy
   :typed typed})
