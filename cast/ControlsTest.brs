sub main()
    for each ip in ["10.0.0.2","172.16.0.1","172.31.255.2","192.168.2.5"]
        if not privateIP(ip) then print "FAIL LAN"
    end for
    for each ip in ["8.8.8.8","127.0.0.1","192.168.0.1/foo","192.168.01.2","10.10.10.256","172.32.0.2"]
        if privateIP(ip) then print "FAIL bad IP"
    end for
    if actionFor("OK",true)<>"click" or actionFor("OK",false)<>"ok" then print "FAIL ok"
    if actionFor("left",true)<>"mleft" or actionFor("up",false)<>"up" then print "FAIL arrow"
    if actionFor("fastforward",false)<>"tab" or actionFor("play",true)<>"play" then print "FAIL controls"
    if actionFor("home",true)<>"" then print "FAIL unknown"
    if tileChoice(0,"up")<>12 or tileChoice(15,"down")<>3 then print "FAIL vertical wrap"
    if tileChoice(15,"right")<>0 or tileChoice(0,"left")<>15 then print "FAIL horizontal wrap"
    print "Controls complete"
end sub
