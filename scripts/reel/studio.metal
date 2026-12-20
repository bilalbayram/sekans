#include <metal_stdlib>
using namespace metal;
struct Frame {float4 setup, bg, prev, text;};
struct Part {
    float4 center, size, axisX, axisY, axisZ, paint, decal, params;
    float3 local(float3 v) const constant {
        return float3(dot(v,axisX.xyz),dot(v,axisY.xyz),dot(v,axisZ.xyz));
    }
    // Extruded round rect, with an independent radius on the front lip.
    float sdf(float3 p) const constant {
        float3 q=abs(p)-size.xyz;
        float2 d=q.xy+size.w;
        float2 j=float2(length(max(d,0.f))+min(max(d.x,d.y),0.f)-size.w,q.z)+center.w;
        return length(max(j,0.f))+min(max(j.x,j.y),0.f)-center.w;
    }
};
constant float3 light=float3(-.52,.69,.504);
constexpr sampler linearFilter(coord::pixel, filter::linear);
constexpr sampler trilinear(coord::normalized, filter::linear,mip_filter::linear);
float3 backdrop(float2 uv, constant Frame& f){
    float r=length((uv-float2(.5,.76))*float2(.8,1));
    float3 base=mix(f.bg.rgb,f.prev.rgb,smoothstep(f.bg.w-.15,f.bg.w+.15,r));
    return base*(1.05-.11*r)+.042*exp(-12*r*r);
}
float hit(float3 ro,float3 rd, constant Part &b,float limit){
    float3 o=b.local(ro-b.center.xyz), v=b.local(rd);
    float3 inv=1.f/(v+1e-8f), c=-o*inv, e=abs(inv)*b.size.xyz;
    float t=max(0.f,max3((c-e).x,(c-e).y,(c-e).z));
    float end=min(limit,min3((c+e).x,(c+e).y,(c+e).z));
    if(t>=end) return limit;
    for(int i=0;i<26;i++){
        float d=b.sdf(o+t*v);
        if(d<.00045f) return t;
        t+=d;
        if(t>end) break;
    }
    return limit;
}
float lighting(float3 p,float3 n,constant Part *parts,int count,int skip){
    float shadow=1,ao=1;
    for(int i=0;i<count;i++){
        if(i==skip || parts[i].params.z==0) continue;
        constant Part &b=parts[i];
        float3 o=b.local(p-b.center.xyz);
        float3 v=b.local(light);
        float h=dot(-o,v);
        float dist=b.sdf(o);
        ao=min(ao,1.f-.24f*exp(-dist*4.f)*smoothstep(-.06f,.12f,dot(-o,n)+.05f));
        if (h < -b.params.x || length(o+h*v) > b.params.x+max(0.f,h)*.31f) continue;
        float t=max(.009f,dist*.8f);
        for(int k=0;k<12 && t<h+b.params.x+.1f;k++){
            float d=b.sdf(o+t*v);
            shadow=min(shadow,d/(.26f*t+.009f));
            if(shadow<.005f) break;
            t+=max(.012f,d);
        }
    }
    return ao*(.74f+.26f*smoothstep(0.f,1.f,shadow));
}
float3 ray(float3 ro,float3 rd,constant Part *parts,constant Frame &f,texture2d<float> atlas,float2 uv){
    int count=int(f.setup.x),id=-1;
    float ground=rd.y<-.0001f ? -ro.y/rd.y : 1000.f;
    float t=ground;
    for(int i=0;i<count;i++){
        float d=hit(ro,rd,parts[i],t);
        if(d<t){t=d; id=i;}
    }
    float3 bg=backdrop(uv,f);
    float3 p=ro+t*rd;
    float3 floorCol=bg;
    bool reflection=id<0;
    if(reflection){
        if(abs(p.z)>7.f) return bg;
        floorCol*=lighting(p,float3(0,1,0),parts,count,-1);
        if(p.z< -2.4f || p.z>4.6f) return floorCol;
        rd.y=-rd.y;
        ro=p; t=6.f;
        for(int i=0;i<count;i++){
            float d=hit(ro,rd,parts[i],t);
            if(d<t){t=d;id=i;}
        }
        if(id<0) return floorCol;
        p=ro+rd*t;
    }
    constant Part &b=parts[id];
    float3 a=b.local(p-b.center.xyz);
    const float3 dx=float3(.001,0,0),dy=dx.zxy,dz=dx.yzx;
    float3 ln=normalize(float3(b.sdf(a+dx)-b.sdf(a-dx),b.sdf(a+dy)-b.sdf(a-dy),b.sdf(a+dz)-b.sdf(a-dz)));
    float3 n=ln.x*b.axisX.xyz+ln.y*b.axisY.xyz+ln.z*b.axisZ.xyz;
    float3 albedo=b.paint.rgb;
    if(b.decal.z>0 && ln.z>.4f){
        float2 st=a.xy/b.size.xy*float2(.5,-.5)+.5;
        float lod=log2(max(.01f,b.decal.z*4.f/(b.size.x*f.setup.y)));
        float4 ink=atlas.sample(trilinear,(b.decal.xy+st*b.decal.zw)/4096.f,level(lod));
        albedo=mix(albedo,ink.rgb,ink.a);
    }
    float3 r=reflect(rd,n);
    float fres=pow(saturate(1.f+dot(n,rd)),3.f);
    float key=max(dot(n,light),0.f);
    float3 col=albedo*(.79f+.36f*key+.09f*n.y)+.04f*bg*(1.f-key);
    // Two broad softboxes and a strip reflected in the enamel.
    float spec=.74*pow(saturate(dot(r,normalize(float3(-.7,.86,.62)))),16.f)
        +.45*pow(saturate(dot(r,normalize(float3(.85,.44,-.65)))),24.f)
        +.29*exp(-110*(r.x-.74)*(r.x-.74))*smoothstep(-.2f,.4f,r.y);
    col+=b.paint.w*(spec+.32*fres+.075*max(0.f,r.y));
    if(reflection) return mix(floorCol,col,.21f*exp(-.68f*t));
    col*=lighting(p+n*.004f,n,parts,count,id);
    col*=1.f-.17f*exp(-7.f*max(p.y,0.f));
    return col;
}
kernel void draw(constant Frame &f [[buffer(0)]],constant Part *parts [[buffer(1)]],
                 device uchar4 *out [[buffer(2)]],texture2d<float> atlas [[texture(0)]],
                 uint2 xy [[thread_position_in_grid]]){
    int samples=int(f.setup.w);
    float3 color=0;
    float2 pos=float2(xy)+.5;
    float2 size=f.setup.yz;
    float2 uv=pos/size;
    float3 forward=normalize(float3(0,-.19,-1));
    float3 eye=float3(0,2.2,0)-forward*16.f;
    for(int j=0;j<samples;j++){
        float2 offset=samples==1?float2(0):fract(float2(j+.5f)*float2(1.f/samples,3.f/samples))-.5f;
        float2 q=((pos+offset)/size-float2(.5,.465))*float2(8,-10);
        float3 rd=normalize(16.f*forward+float3(q.x,0,0)+q.y*float3(0,-forward.z,forward.y));
        color+=ray(eye,rd,parts,f,atlas,uv);
    }
    color/=samples;
    float2 pt=uv*float2(1080,1350);
    float noise=fract(52.982f*fract(dot(pos,float2(.06711056,.00583715))))-.5f;
    color+=noise*.009f;
    if(pt.y<144.f || pt.y>995.f){
        bool top=pt.y<144.f;
        float2 where=top?float2(pt.x,f.text.x+pt.y):float2(pt.x+f.text.z,f.text.y+pt.y-995.f-f.text.w);
        float4 ink=atlas.sample(linearFilter,where);
        if(top || (pt.y-995.f-f.text.w>=0 && pt.y-995.f-f.text.w<355))
            color=mix(color,ink.rgb,ink.a*(top?1.f:f.prev.w));
    }
    out[xy.y*uint(size.x)+xy.x]=uchar4(uchar3(saturate(color)*255.f+.5f),255);
}
