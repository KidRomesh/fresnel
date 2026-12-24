#version 440
// Fresnel's own glass: takes the blurred picture, keeps its colours, bends it at the rim.
// Compiled by packaging/shader.sh; the result is kept next to this file.
layout(location=0) in vec2 qt_TexCoord0; layout(location=0) out vec4 outc;
layout(std140,binding=0) uniform buf{ mat4 qt_Matrix; float qt_Opacity; float radius; float light; float body; vec2 size; vec4 tint; };
layout(binding=1) uniform sampler2D source; layout(binding=2) uniform sampler2D sharp;
vec3 lin(vec3 c){return mix(c/12.92,pow((c+.055)/1.055,vec3(2.4)),step(.04045,c));}
vec3 gam(vec3 c){c=clamp(c,0.,1.);return mix(c*12.92,1.055*pow(c,vec3(1./2.4))-.055,step(.0031308,c));}
void main(){
 vec2 px=qt_TexCoord0*size, p=px-size*.5, q=abs(p)-(size*.5-radius);
 float d=-(min(max(q.x,q.y),0.)+length(max(q,vec2(0.)))-radius);
 vec2 n=(q.x>0.&&q.y>0.)?normalize(q):(q.x>q.y?vec2(1,0):vec2(0,1)); n*=-sign(p);
 float t=clamp(1.-d/34.,0.,1.); vec2 uv=(px+n*120.*pow(t,2.4))/size;
 vec3 c=mix(texture(source,uv).rgb,texture(sharp,uv).rgb,pow(t,1.3)*.45);
 vec3 l=lin(c); vec3 m=pow(max(vec3(dot(l,vec3(.4122,.5363,.0514)),dot(l,vec3(.2119,.6807,.1074)),dot(l,vec3(.0883,.2817,.6300))),0.),vec3(1./3.));
 vec3 o=vec3(dot(m,vec3(.21045,.79362,-.00407)),dot(m,vec3(1.97800,-2.42859,.45059)),dot(m,vec3(.02590,.78277,-.80868)));
 float ch=length(o.yz); o.yz*=min(ch*mix(1.3,1.15,light),.085)/(ch+1e-5); 
 // Whatever is behind it, text stays readable: dark glass never gets bright, light glass never dark.
 o.x=mix(.16+.36*o.x,.66+.31*o.x,light);

 m=vec3(o.x+.39634*o.y+.21580*o.z,o.x-.10556*o.y-.06385*o.z,o.x-.08948*o.y-1.29149*o.z); m=m*m*m;
 c=gam(vec3(dot(m,vec3(4.07674,-3.30771,.23097)),dot(m,vec3(-1.26844,2.60976,-.34132)),dot(m,vec3(-.00420,-.70342,1.70761))));
 c=mix(c,tint.rgb,body);
 float a=abs(n.x+n.y)*.707; float rim=clamp(1.-abs(d-1.)/1.1,0.,1.)*(.3+.55*a)+exp(-max(d,0.)/7.)*(.08+.1*a);
 c=mix(c,vec3(1.),clamp(rim,0.,1.)); float k=clamp(d+.5,0.,1.)*qt_Opacity; outc=vec4(c*k,k); }
