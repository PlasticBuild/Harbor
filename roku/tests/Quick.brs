sub main()
    valid=[
        ["2 + 3 * 4","14"],
        ["let x=7; x-=2; x*3","15"],
        ["const price=4.5; price*2","9"],
        ["false && unknown()","false"],
        ["true || missing","true"],
        ["false ? missing : 'yes'","yes"],
        ["!null","true"],
        ["true!==false","true"],
        ["2 === '2'","false"],
        ["'summer'.toUpperCase()","SUMMER"],
        ["'  hello  '.trim()","hello"],
        ["'Lantern'.includes('ant')","true"],
        ["'a,b,c'.split(',').join(' / ')","a / b / c"],
        ["const film={title:'Orbit',length:20}; film.title+' '+film.length","Orbit 20"],
        ["let s=0; for(const x of [1,2,3]) { s+=x; } s","6"],
        ["const f=x=>x*3; f(5)","15"],
        ["function longer(a,b){if(a>b){return a;}else{return b;}} longer(4,7)","7"],
        ["function fact(n){if(n<2){return 1;} return n*fact(n-1);} fact(4)","24"],
        ["[1,2,3,4].filter(x=>x%2===0).map(n=>n*5).join(',')","10,20"],
        ["Math.max(2,6,4)","6"],
        ["Math.floor(2.75)","2"],
        ["Math.round(4.7)","5"],
        ["Math.ceil(-1.3)","-1"],
        ["Math.abs(-3)","3"],
        ["['One','Two'][1].length","3"],
        ["const X=1; const x=2; x+X","3"],
        ["const c='abc'; c[2]","c"],
        ["let a=3; if (a>2) {a+=2;} a","5"],
        ["""she said \""yes\""""","she said ""yes"""],
        ["/* notes */ 4+5 // end","9"],
        ["null===null","true"],
        ["!!''","false"],
        ["'x'+12","x12"],
        ["'Hello World'.toLowerCase()","hello world"],
        ["-7%3","-1"],
        ["let data={users:[{name:'Mika'}]};data.users[0].name","Mika"]
    ]
    for each pair in valid
        r=jsRun(pair[0])
        if r.err<>"" or r.output<>pair[1] then print "FAIL ";pair[0];" => ";r.output;" ";r.err
    end for
    bad=[
        "1/0",
        "const x=2;x=3;",
        "a.b",
        "missing()",
        "fetch('https://example.com')",
        "document.cookie='a'",
        "document.body.innerHTML='x'",
        "function f(){return f();}f()",
        "(2 +",
        "if (true) { let a=1;",
        "1--2",
        "let x=;",
        "while(true){}",
        "1+",
        "const n=1;const n=2;",
        "'oops",
        "let x='hi';x.bad()",
        "document.getElementById('abc').src='bad'",
        "let x=0;for(const a of [1,2,3,4]){for(const b of [1,2,3,4]){for(const c of [1,2,3,4]){for(const d of [1,2,3,4]){x+=1;}}}}x"
    ]
    for each src in bad
        if jsRun(src).err="" then print "FAIL accepted ";src
    end for
    print "COMPLETE ";valid.count();" comparisons, ";bad.count();" invalid or unsupported examples"
end sub
