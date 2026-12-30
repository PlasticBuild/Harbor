' Small JS parser. A script has no reference to the Roku runtime or device.
function jsFail(p as object, why as string) as object
    if p.err="" then p.err=why
    return {k:"undefined",v:""}
end function

function jsTokenize(p as object, src as string) as boolean
    if len(src)>2048
        jsFail(p,"Script exceeds 2048 characters.")
        return false
    end if
    lexer=CreateObject("roRegex","//[^\r\n]*|/\*[\s\S]*?\*/|\s+|""([^""\\\r\n]|\\.)*""|'([^'\\\r\n]|\\.)*'|[a-zA-Z_$][a-zA-Z0-9_$]*|[0-9]+(\.[0-9]+)?|===|!==|&&|\|\||=>|>=|<=|\+=|-=|\+\+|--|.","")
    for each hit in lexer.matchAll(src)
        t=hit[0]
        if t.trim()<>"" and left(t,2)<>"//" and left(t,2)<>"/*"
            if p.tokens.count()>=300
                jsFail(p,"Too many tokens.")
                return false
            end if
            p.tokens.push(t)
        end if
    end for
    p.tokens.push("")
    return true
end function

function jp(p as object) as string
    if p.err<>"" or p.i>=p.tokens.count() then return ""
    return p.tokens[p.i]
end function

function takeJs(p as object,t as string) as boolean
    if jp(p)<>t then return false
    p.i=p.i+1
    return true
end function

sub needJs(p as object,t as string)
    if not takeJs(p,t) then jsFail(p,"Expected "+t)
end sub

function jsName(p as object) as string
    t=jp(p)
    if not p.identifier.isMatch(t)
        jsFail(p,"Expected an identifier.")
        return ""
    end if
    p.i=p.i+1
    return t
end function

function jsString(p as object,t as string) as string
    if len(t)<2
        jsFail(p,"Unclosed string.")
        return ""
    end if
    i=2
    s=""
    while i<len(t)
        c=mid(t,i,1)
        if c="\"
            i=i+1
            c=mid(t,i,1)
            if c="n" then c=chr(10)
            if c="t" then c=chr(9)
            if c="r" then c=chr(13)
        end if
        s=s+c
        i=i+1
    end while
    return s
end function

function jsList(p as object, closing as string, d as integer) as object
    items=[]
    if takeJs(p,closing) then return items
    while p.err=""
        items.push(jsExpr(p,1,d+1))
        if not takeJs(p,",") then exit while
    end while
    needJs(p,closing)
    return items
end function

function jsExpr(p as object, minimum as integer,d as integer) as object
    if d>18 then return jsFail(p,"Expression too deep.")
    t=jp(p)
    if t="" then return jsFail(p,"Expected expression.")
    p.i=p.i+1
    if t="("
        a=jsExpr(p,1,d+1)
        needJs(p,")")
    else if t="["
        a={k:"arrayExpr",items:jsList(p,"]",d)}
    else if t="{"
        fields=[]
        if not takeJs(p,"}")
            while p.err=""
                key=jp(p)
                if left(key,1)=chr(34) or left(key,1)="'"
                    p.i=p.i+1
                    key=jsString(p,key)
                else
                    key=jsName(p)
                end if
                needJs(p,":")
                fields.push({key:key,expr:jsExpr(p,1,d+1)})
                if not takeJs(p,",") then exit while
            end while
            needJs(p,"}")
        end if
        a={k:"recordExpr",items:fields}
    else if t="!" or t="-" or t="+"
        a={k:"unary",op:t,rhs:jsExpr(p,9,d+1)}
    else if t="true" or t="false"
        a={k:"boolean",v:(t="true")}
    else if t="null"
        a={k:"null",v:""}
    else if left(t,1)=chr(34) or left(t,1)="'"
        a={k:"string",v:jsString(p,t)}
    else if p.numeric.isMatch(t)
        if len(t)>9 then return jsFail(p,"Number too long.")
        a={k:"number",v:val(t)}
    else if p.identifier.isMatch(t)
        if takeJs(p,"=>")
            a={k:"arrow",param:t,body:jsExpr(p,1,d+1)}
        else
            a={k:"name",id:t}
        end if
    else
        return jsFail(p,"Unsupported token: "+left(t,20))
    end if
    while p.err=""
        if takeJs(p,".")
            member=jsName(p)
            a={k:"get",base:a,prop:{k:"string",v:member}}
        else if takeJs(p,"[")
            idx=jsExpr(p,1,d+1)
            needJs(p,"]")
            a={k:"get",base:a,prop:idx}
        else if takeJs(p,"(")
            a={k:"call",base:a,items:jsList(p,")",d)}
        else if minimum=1 and takeJs(p,"?")
            good=jsExpr(p,1,d+1)
            needJs(p,":")
            a={k:"choice",test:a,good:good,bad:jsExpr(p,1,d+1)}
        else
            op=jp(p)
            prec=p.precedence[op]
            if prec=invalid then exit while
            if prec<minimum then exit while
            p.i=p.i+1
            b=jsExpr(p,prec+1,d+1)
            a={k:"binary",op:op,lhs:a,rhs:b}
        end if
    end while
    return a
end function

function jsBlock(p as object,d as integer) as object
    stmts=[]
    if d>10
        jsFail(p,"Too many nested blocks.")
        return stmts
    end if
    if d>0 then needJs(p,"{")
    while jp(p)<>"" and jp(p)<>"}"
        if not takeJs(p,";")
            if takeJs(p,"if")
                needJs(p,"(")
                test=jsExpr(p,1,0)
                needJs(p,")")
                yes=jsBlock(p,d+1)
                no=[]
                if takeJs(p,"else") then no=jsBlock(p,d+1)
                stmts.push({k:"if",test:test,yes:yes,no:no})
            else if takeJs(p,"function")
                fname=jsName(p)
                needJs(p,"(")
                params=[]
                if jp(p)<>")"
                    while p.err=""
                        params.push(jsName(p))
                        if not takeJs(p,",") then exit while
                    end while
                end if
                needJs(p,")")
                stmts.push({k:"fn",id:fname,params:params,body:jsBlock(p,d+1)})
            else if takeJs(p,"for")
                needJs(p,"(")
                if not takeJs(p,"let") then needJs(p,"const")
                varname=jsName(p)
                needJs(p,"of")
                seq=jsExpr(p,1,0)
                needJs(p,")")
                stmts.push({k:"for",id:varname,seq:seq,body:jsBlock(p,d+1)})
            else
                kw=jp(p)
                if kw="let" or kw="const" or kw="var"
                    p.i=p.i+1
                    varname=jsName(p)
                    needJs(p,"=")
                    stmt={k:"declare",id:varname,fixed:(kw="const"),expr:jsExpr(p,1,0)}
                else if takeJs(p,"return")
                    stmt={k:"return",expr:jsExpr(p,1,0)}
                else
                    x=jsExpr(p,1,0)
                    op=jp(p)
                    if op="=" or op="+=" or op="-="
                        p.i=p.i+1
                        stmt={k:"set",dest:x,op:op,expr:jsExpr(p,1,0)}
                    else
                        stmt={k:"expr",expr:x}
                    end if
                end if
                stmts.push(stmt)
                if jp(p)<>"" and jp(p)<>"}" then needJs(p,";")
            end if
        end if
    end while
    if d>0 then needJs(p,"}")
    return stmts
end function

function jsRun(src as string, pageTitle="" as string) as object
    p={tokens:[],i:0,err:"",fuel:1200,joinDepth:0,frames:[[]],writes:[],title:pageTitle,logs:[],calls:0}
    p.identifier=CreateObject("roRegex","^[a-zA-Z_$][a-zA-Z0-9_$]*$","")
    p.numeric=CreateObject("roRegex","^[0-9]+(\.[0-9]+)?$","")
    p.precedence={"||":2,"&&":3,"===":4,"!==":4,"<":5,">":5,"<=":5,">=":5,"+":6,"-":6,"*":7,"/":7,"%":7}
    if jsTokenize(p,src)
        program=jsBlock(p,0)
        if jp(p)<>"" then jsFail(p,"Unexpected closing brace.")
        if p.err=""
            finalVal=jsExecute(p,program)
            if p.err="" then output=jsText(p,finalVal)
        end if
    end if
    if p.err<>"" then return {err:p.err}
    return {err:"",output:output,title:p.title,writes:p.writes,logs:p.logs}
end function