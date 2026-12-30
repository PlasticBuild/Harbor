' JS values are tagged records, never handles to host components.
function jsU() as object
    return {k:"undefined",v:""}
end function

function jsBool(v as boolean) as object
    return {k:"boolean",v:v}
end function

function jsNum(p as object,n as dynamic) as object
    if abs(n)>1000000000 then return jsFail(p,"Number outside supported range.")
    return {k:"number",v:n}
end function

function jsStr(p as object,s as string) as object
    if len(s)>2048 then return jsFail(p,"Text output too long.")
    return {k:"string",v:s}
end function

function jsTruth(a as object) as boolean
    if a.k="boolean" then return a.v
    if a.k="number" then return a.v<>0
    if a.k="string" then return a.v<>""
    return a.k<>"undefined" and a.k<>"null"
end function

function jsText(p as object,a as object) as string
    if a.k="string" then return a.v
    if a.k="number" then return a.v.toStr()
    if a.k="boolean"
        if a.v then return "true"
        return "false"
    end if
    if a.k="record" then return "[object Object]"
    if a.k="array"
        if p.joinDepth>=12
            jsFail(p,"Too many nested arrays.")
            return ""
        end if
        p.joinDepth=p.joinDepth+1
        result=jsJoin(p,a,",")
        p.joinDepth=p.joinDepth-1
        return result
    end if
    return a.k
end function

function jsJoin(p as object,a as object,sep as string) as string
    s=""
    for i=0 to a.v.count()-1
        p.fuel=p.fuel-1
        if p.fuel<1 or p.err<>""
            jsFail(p,"Execution limit reached.")
            return ""
        end if
        if i>0 then s=s+sep
        x=a.v[i]
        if x.k<>"undefined" and x.k<>"null" then s=s+jsText(p,x)
        if len(s)>2048
            jsFail(p,"Text output too long.")
            return ""
        end if
    end for
    return s
end function

function jsLookup(p as object,id as string) as dynamic
    for i=p.frames.count()-1 to 0 step -1
        for each binding in p.frames[i]
            if binding.id=id then return binding
        end for
    end for
    return invalid
end function

sub jsBind(p as object,id as string,value as object,fixed as boolean)
    frame=p.frames[p.frames.count()-1]
    for each slot in frame
        if slot.id=id
            jsFail(p,"Duplicate name: "+id)
            return
        end if
    end for
    frame.push({id:id,value:value,fixed:fixed})
end sub

function jsBinary(p as object,op as string,a as object,b as object) as object
    if op="===" or op="!=="
        same=false
        if a.k=b.k
            if a.k="number" or a.k="string" or a.k="boolean" or a.k="null" or a.k="undefined"
                same=(a.v=b.v)
            else
                return jsFail(p,"Object identity is unavailable.")
            end if
        end if
        if op="!==" then same=not same
        return jsBool(same)
    end if
    if op="+" and (a.k="string" or b.k="string") then return jsStr(p,jsText(p,a)+jsText(p,b))
    if a.k<>"number" or b.k<>"number" then return jsFail(p,"Expected two numbers.")
    x=a.v
    y=b.v
    if op="+" then return jsNum(p,x+y)
    if op="-" then return jsNum(p,x-y)
    if op="*" then return jsNum(p,x*y)
    if op="<" then return jsBool(x<y)
    if op=">" then return jsBool(x>y)
    if op="<=" then return jsBool(x<=y)
    if op=">=" then return jsBool(x>=y)
    if y=0 then return jsFail(p,"Division by zero is unsupported.")
    if op="/" then return jsNum(p,x/y)
    if op="%" then return jsNum(p,x-fix(x/y)*y)
    return jsFail(p,"Unsupported operator.")
end function

function jsRead(p as object,a as object,key as string) as object
    if a.k="record"
        for i=a.v.count()-1 to 0 step -1
            if a.v[i].key=key then return a.v[i].value
        end for
        return jsU()
    end if
    if a.k="document" and key="title" then return jsStr(p,p.title)
    if a.k="string" or a.k="array"
        if a.k="array"
            size=a.v.count()
        else
            size=len(a.v)
        end if
        if key="length" then return jsNum(p,size)
        if not p.numeric.isMatch(key) or len(key)>6 then return jsU()
        i=val(key)
        if i>=size or i<>int(i) then return jsU()
        if a.k="array" then return a.v[int(i)]
        return jsStr(p,mid(a.v,int(i)+1,1))
    end if
    return jsFail(p,"Unsupported property: "+left(key,32))
end function

function jsApply(p as object,fn as object,args as object,d as integer) as object
    if p.calls>=5 or d>22 then return jsFail(p,"Call limit reached.")
    if fn.k<>"fn" and fn.k<>"arrow" then return jsFail(p,"Expected a function.")
    p.frames.push([])
    p.calls=p.calls+1
    if fn.k="arrow"
        if args.count()>0 then jsBind(p,fn.param,args[0],false)
        v=jsEval(p,fn.body,d+1)
    else
        for i=0 to fn.params.count()-1
            value=jsU()
            if i<args.count() then value=args[i]
            jsBind(p,fn.params[i],value,false)
        end for
        jsExecute(p,fn.body)
        v=jsU()
        if p.ret<>invalid then v=p.ret
        p.ret=invalid
    end if
    p.calls=p.calls-1
    p.frames.pop()
    return v
end function

function jsMethod(p as object,a as object,key as string,args as object,d as integer) as object
    if args.count()>0
        arg=args[0]
    else
        arg=jsU()
    end if
    if a.k="document" and arg.k="string"
        id=arg.v
        if key="querySelector" and left(id,1)="#"
            id=mid(id,2)
        else if key<>"getElementById"
            return jsFail(p,"Only ID selectors are supported.")
        end if
        if len(id)>64 or id="" then return jsFail(p,"Invalid target.")
        return {k:"element",id:id}
    end if
    if a.k="console" and key="log"
        if p.logs.count()<6 then p.logs.push(left(jsText(p,arg),128))
        return jsU()
    end if
    if a.k="string"
        if key="toUpperCase" then return jsStr(p,ucase(a.v))
        if key="toLowerCase" then return jsStr(p,lcase(a.v))
        if key="trim" then return jsStr(p,a.v.trim())
        if key="includes" and arg.k="string" then return jsBool(instr(1,a.v,arg.v)>0)
        if key="split" and arg.k="string"
            if arg.v="" or len(a.v)>256 then return jsFail(p,"Unsupported split.")
            arr=[]
            for each part in a.v.split(arg.v)
                arr.push(jsStr(p,part))
            end for
            return {k:"array",v:arr}
        end if
    end if
    if a.k="Math" and arg.k="number"
        if key="floor" then return jsNum(p,int(arg.v))
        if key="ceil" then return jsNum(p,-int(-arg.v))
        if key="round" then return jsNum(p,int(arg.v+0.5))
        if key="abs" then return jsNum(p,abs(arg.v))
        if key="max" or key="min"
            n=arg.v
            for each item in args
                if item.k<>"number" then return jsFail(p,"Expected numbers.")
                if key="max" and item.v>n then n=item.v
                if key="min" and item.v<n then n=item.v
            end for
            return jsNum(p,n)
        end if
    end if
    if a.k="array"
        if key="join"
            sep=","
            if arg.k="string" then sep=arg.v
            return jsStr(p,jsJoin(p,a,sep))
        end if
        if key="map" or key="filter"
            arr=[]
            for each item in a.v
                value=jsApply(p,arg,[item],d+1)
                if p.err<>"" then return jsU()
                if key="map"
                    arr.push(value)
                else if jsTruth(value)
                    arr.push(item)
                end if
            end for
            return {k:"array",v:arr}
        end if
    end if
    return jsFail(p,"Unsupported method: "+left(key,32))
end function

function jsEval(p as object,x as object,d as integer) as object
    p.fuel=p.fuel-1
    if p.fuel<1 or d>24 or p.err<>"" then return jsFail(p,"Execution limit reached.")
    k=x.k
    if k="string" or k="number" or k="boolean" or k="null" or k="arrow" then return x
    if k="name"
        binding=jsLookup(p,x.id)
        if binding<>invalid then return binding.value
        if x.id="Math" or x.id="document" or x.id="console" then return {k:x.id}
        if x.id="undefined" then return jsU()
        return jsFail(p,"Unknown name: "+left(x.id,32))
    end if
    if k="unary"
        a=jsEval(p,x.rhs,d+1)
        if x.op="!" then return jsBool(not jsTruth(a))
        if a.k<>"number" then return jsFail(p,"Number required.")
        if x.op="-" then return jsNum(p,-a.v)
        return a
    end if
    if k="binary"
        a=jsEval(p,x.lhs,d+1)
        if x.op="&&" or x.op="||"
            if (x.op="&&" and not jsTruth(a)) or (x.op="||" and jsTruth(a)) then return a
            return jsEval(p,x.rhs,d+1)
        end if
        b=jsEval(p,x.rhs,d+1)
        return jsBinary(p,x.op,a,b)
    end if
    if k="choice"
        if jsTruth(jsEval(p,x.test,d+1)) then return jsEval(p,x.good,d+1)
        return jsEval(p,x.bad,d+1)
    end if
    if k="get"
        a=jsEval(p,x.base,d+1)
        prop=jsEval(p,x.prop,d+1)
        return jsRead(p,a,jsText(p,prop))
    end if
    if k="recordExpr"
        pairs=[]
        for each field in x.items
            pairs.push({key:field.key,value:jsEval(p,field.expr,d+1)})
        end for
        return {k:"record",v:pairs}
    end if
    args=[]
    for each item in x.items
        args.push(jsEval(p,item,d+1))
    end for
    if k="arrayExpr" then return {k:"array",v:args}
    if x.base.k="get"
        a=jsEval(p,x.base.base,d+1)
        prop=jsEval(p,x.base.prop,d+1)
        return jsMethod(p,a,jsText(p,prop),args,d+1)
    end if
    return jsApply(p,jsEval(p,x.base,d+1),args,d+1)
end function

function jsSet(p as object,stmt as object,value as object) as object
    dest=stmt.dest
    if dest.k="name"
        binding=jsLookup(p,dest.id)
        if binding=invalid then return jsFail(p,"Undeclared variable.")
        if binding.fixed then return jsFail(p,"Cannot change a constant.")
        if stmt.op<>"=" then value=jsBinary(p,left(stmt.op,1),binding.value,value)
        binding.value=value
        return value
    end if
    if dest.k="get" and stmt.op="="
        target=jsEval(p,dest.base,0)
        key=jsText(p,jsEval(p,dest.prop,0))
        if target.k="document" and key="title"
            p.title=left(jsText(p,value),120)
            return value
        end if
        if target.k="element" and (key="textContent" or key="innerText")
            if p.writes.count()>=16 then return jsFail(p,"Too many text changes.")
            p.writes.push({id:target.id,txt:left(jsText(p,value),512)})
            return value
        end if
    end if
    return jsFail(p,"Unsupported assignment.")
end function

function jsExecute(p as object,stmts as object) as object
    v=jsU()
    for each stmt in stmts
        if p.ret<>invalid or p.err<>"" then exit for
        p.fuel=p.fuel-1
        if p.fuel<1 then return jsFail(p,"Execution limit reached.")
        if stmt.k="fn"
            jsBind(p,stmt.id,stmt,true)
        else if stmt.k="if"
            condition=jsTruth(jsEval(p,stmt.test,0))
            p.frames.push([])
            if condition
                v=jsExecute(p,stmt.yes)
            else
                v=jsExecute(p,stmt.no)
            end if
            p.frames.pop()
        else if stmt.k="for"
            seq=jsEval(p,stmt.seq,0)
            if seq.k<>"array" then return jsFail(p,"Expected array after of.")
            for each element in seq.v
                p.fuel=p.fuel-1
                if p.fuel<1 then return jsFail(p,"Loop limit reached.")
                p.frames.push([])
                jsBind(p,stmt.id,element,true)
                v=jsExecute(p,stmt.body)
                p.frames.pop()
                if p.ret<>invalid or p.err<>"" then exit for
            end for
        else
            v=jsEval(p,stmt.expr,0)
            if stmt.k="declare"
                jsBind(p,stmt.id,v,stmt.fixed)
                v=jsU()
            else if stmt.k="return"
                if p.calls=0 then return jsFail(p,"Return outside function.")
                p.ret=v
            else if stmt.k="set"
                v=jsSet(p,stmt,v)
            end if
        end if
    end for
    return v
end function