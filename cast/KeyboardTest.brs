sub main()
    seen={}
    for each keys in [typeKeys(false,false),typeKeys(true,false),typeKeys(false,true)]
        if keys.count()<>50 then print "FAIL count"
        for i=0 to 39
            if len(keys[i])<>1 then print "FAIL label"
            seen[asc(keys[i]).toStr()]=true
        end for
    end for
    for i=33 to 126
        if seen[i.toStr()]<>true then print "FAIL missing";i
    end for
    if keyMove(0,"up")<>40 or keyMove(49,"right")<>0 then print "FAIL wrap"
    print "Keyboard checks complete"
end sub
