// Two lists by hand. C: linked cells as elmx has today. B: a block and a position in it, chained on conflict.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <time.h>
#define NI __attribute__((noinline))
typedef int64_t I;
static size_t held, peak; static inline void hold(size_t n){held+=n; if(held>peak)peak=held;}
// one allocator for both: free lists by size to 1 KiB from 64 KiB pages, malloc past that
static void *fl[129]; static char *bump,*bend;
static inline void *al(size_t w){ hold(w*8); if(w>128) return malloc(w*8); void*p=fl[w]; if(p){fl[w]=*(void**)p;return p;}
  if(__builtin_expect(bend-bump<(long)(w*8),0)){bump=malloc(1<<16);bend=bump+(1<<16);} p=bump;bump+=w*8;return p;}
static inline void fr(void*p,size_t w){ held-=w*8; if(w>128){free(p);return;} *(void**)p=fl[w];fl[w]=p;}
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}

// ---- cells: header, tail, K words
#define CELLS(K) \
typedef struct C##K{I rc;struct C##K*t;I v[K];}C##K; \
static inline C##K*c##K(C##K*t){C##K*c=al(2+K);c->rc=1;c->t=t;return c;} \
static inline void cdrop##K(C##K*c){while(c&&--c->rc==0){C##K*t=c->t;fr(c,2+K);c=t;}}
CELLS(1) CELLS(4)
// ---- blocks: header of 4 words, then elements of K words, filled from the back by cons
typedef struct B{int32_t rc,cap;int32_t used,end;struct B*next;I noff;I v[];}B;
typedef struct{B*b;I o;}L;
#define NIL ((L){0,0})
static inline size_t words(I cap,int K){size_t w=4+cap*K; return w;}
static B*blk(I cap,int K){B*b=al(words(cap,K));b->rc=1;b->cap=cap;b->used=b->end=cap;b->next=0;b->noff=0;return b;}
static NI void bfree(B*b,int K){while(b&&--b->rc==0){B*n=b->next;fr(b,words(b->cap,K));b=n;}}
static inline void bdrop(L l,int K){if(l.b)bfree(l.b,K);}
static NI L grow(L l,int K){ // no room in front: sole owner moves to a larger block, anyone else starts a new one before it
  if(l.b&&l.b->rc==1&&!l.b->next){I n=l.b->end-l.o,cap=n*2<4?4:n*2;B*b=blk(cap,K);memcpy(b->v+(cap-n)*K,l.b->v+l.o*K,n*K*8);b->used=cap-n;fr(l.b,words(l.b->cap,K));return(L){b,cap-n};}
  B*b=blk(3,K);b->next=l.b;b->noff=l.o;return(L){b,3};}
static inline L front(L l,int K){ // room for one element before l
  if(l.b&&l.b->rc==1)l.b->used=l.o;
  if(!l.b||l.b->used!=l.o||l.o==0)l=grow(l,K);
  l.o--;l.b->used=l.o;return l;}
static inline L hop(L l){return l.b&&l.o==l.b->end?(L){l.b->next,l.b->noff}:l;}

// ---- walk
NI I cwalk(C1*c){I s=0;for(;c;c=c->t)s+=c->v[0]%7;return s;}
NI I bwalk(L l){I s=0;for(B*b=l.b;b;l.o=b->noff,b=b->next)for(I i=l.o,e=b->end;i<e;i++)s+=b->v[i]%7;return s;}
// ---- add to the front
NI C1*cbuild(I n){C1*c=0;for(I i=0;i<n;i++){C1*d=c1(c);d->v[0]=i;c=d;}return c;}
NI L bbuild(I n){L l=NIL;for(I i=0;i<n;i++){l=front(l,1);l.b->v[l.o]=i;}return l;}
// ---- points moved in place
typedef union{I i;double d;}U;
NI C4*cpts(I n){C4*c=0;for(I i=n;i>0;i--){C4*d=c4(c);double*p=(double*)d->v;p[0]=i;p[1]=0;p[2]=1;p[3]=i%7;c=d;}return c;}
NI L bpts(I n){L l=NIL;for(I i=n;i>0;i--){l=front(l,4);double*p=(double*)(l.b->v+l.o*4);p[0]=i;p[1]=0;p[2]=1;p[3]=i%7;}return l;}
NI C4*cmove(C4*c){C4*r=c;for(;c;c=c->t){if(c->rc!=1)abort();double*p=(double*)c->v;p[0]+=p[2];p[1]+=p[3];}return r;}
NI L bmove(L l){if(l.b->rc!=1)abort();for(I i=l.o;i<l.b->end;i++){double*p=(double*)(l.b->v+i*4);p[0]+=p[2];p[1]+=p[3];}return l;}
// ---- queens: one tail, extended many ways
NI I csafe(C1*c,I q){I d=1;for(;c;c=c->t,d++){I x=c->v[0];if(x==q||x==q+d||x==q-d)return 0;}return 1;}
NI I bsafe(L l,I q){I d=1;for(l=hop(l);l.b;l=hop((L){l.b,l.o+1}),d++){I x=l.b->v[l.o];if(x==q||x==q+d||x==q-d)return 0;}return 1;}
NI I cq(C1*c,I k,I n){if(k==0)return 1;I s=0;for(I q=0;q<n;q++)if(csafe(c,q)){if(c)c->rc++;C1*d=c1(c);d->v[0]=q;s+=cq(d,k-1,n);cdrop1(d);}return s;}
NI I bq(L l,I k,I n){if(k==0)return 1;I s=0;for(I q=0;q<n;q++)if(bsafe(l,q)){if(l.b)l.b->rc++;L d=front(l,1);d.b->v[d.o]=q;s+=bq(d,k-1,n);bdrop(d,1);}return s;}
// ---- front to back: map, filter and append, as f x :: map f rest
static inline L back(L l,int K){ // room for one more at the end; l is the only holder
  if(l.b&&l.b->end<l.b->cap)return l; I n=l.b?l.b->end-l.o:0,cap=n*2<4?4:n*2;B*b=blk(cap,K);b->used=0;b->end=n;
  if(l.b){memcpy(b->v,l.b->v+l.o*K,n*K*8);fr(l.b,words(l.b->cap,K));}return(L){b,0};}
NI C1*cmap(C1*c){C1*r=0,**at=&r;for(;c;c=c->t){C1*d=c1(0);d->v[0]=c->v[0]*3;*at=d;at=&d->t;}return r;}
NI L bmap(L l){I n=0;for(B*b=l.b,*x=b;x;x=0)n=b->end-l.o;if(!l.b)return l;B*r=blk(n,1);r->used=0;r->end=0;L o={r,0};for(L i=hop(l);i.b;i=hop((L){i.b,i.o+1})){o=back(o,1);o.b->v[o.b->end++]=i.b->v[i.o]*3;}return o;}
NI C1*cfil(C1*c){C1*r=0,**at=&r;for(;c;c=c->t)if(c->v[0]%3){C1*d=c1(0);d->v[0]=c->v[0];*at=d;at=&d->t;}return r;}
NI L bfil(L l){L o=NIL;for(L i=hop(l);i.b;i=hop((L){i.b,i.o+1})){I x=i.b->v[i.o];if(x%3){o=back(o,1);o.b->v[o.b->end++]=x;}}return o;}
NI L bpush(I n){L l=NIL;for(I i=0;i<n;i++){l=back(l,1);l.b->v[l.b->end++]=i;}return l;}
#define T(name,n,cexp,bexp){double bc=1e9,bb=1e9;I rc=0,rb=0;size_t mc=0,mb=0;for(int r=0;r<5;r++){size_t h=held;peak=held;double t=now();cexp;t=now()-t;if(t<bc)bc=t;mc=peak-h;h=held;peak=held;t=now();bexp;t=now()-t;if(t<bb)bb=t;mb=peak-h;}\
 if(rc!=rb){printf("%s DIFFERS %ld %ld\n",name,rc,rb);return 1;}printf("%-34s cells %7.2f ms %7zu KB   blocks %7.2f ms %7zu KB   %5.2fx\n",name,bc,mc>>10,bb,mb>>10,bc/bb);}
int main(void){
 C1*c=cbuild(100000);L b=bbuild(100000);
 T("walk 100k ints, 100 times",0,{rc=0;for(int i=0;i<100;i++)rc+=cwalk(c);},{rb=0;for(int i=0;i<100;i++)rb+=bwalk(b);});
 T("build 1M with ::, sum, free",0,{C1*x=cbuild(1000000);rc=cwalk(x);cdrop1(x);},{L x=bbuild(1000000);rb=bwalk(x);bdrop(x,1);});
 T("move 100k points, 100 times",0,{C4*x=cpts(100000);for(int i=0;i<100;i++)x=cmove(x);rc=((double*)x->v)[0];cdrop4(x);},{L x=bpts(100000);for(int i=0;i<100;i++)x=bmove(x);rb=((double*)(x.b->v+x.o*4))[0];bdrop(x,4);});
 for(int n=1;n<=3;n+=2){char s[64];sprintf(s,"5M lists of %d, made, read, freed",n);T(s,0,{rc=0;for(I i=0;i<5000000;i++){C1*x=cbuild(n);rc+=cwalk(x);cdrop1(x);}},{rb=0;for(I i=0;i<5000000;i++){L x=bbuild(n);rb+=bwalk(x);bdrop(x,1);}});}
 {enum{M=300000};C1**xs=malloc(M*sizeof*xs);L*ys=malloc(M*sizeof*ys);T("300k lists of 3 kept",0,{for(I i=0;i<M;i++)xs[i]=cbuild(3);rc=0;for(I i=0;i<M;i++)rc+=cwalk(xs[i]);for(I i=0;i<M;i++)cdrop1(xs[i]);},{for(I i=0;i<M;i++)ys[i]=bbuild(3);rb=0;for(I i=0;i<M;i++)rb+=bwalk(ys[i]);for(I i=0;i<M;i++)bdrop(ys[i],1);});
 T("300k lists on one shared tail of 20",0,{C1*t=cbuild(20);for(I i=0;i<M;i++){t->rc++;xs[i]=c1(t);xs[i]->v[0]=i;}rc=0;for(I i=0;i<M;i++)rc+=cwalk(xs[i]);for(I i=0;i<M;i++)cdrop1(xs[i]);cdrop1(t);},{L t=bbuild(20);for(I i=0;i<M;i++){t.b->rc++;ys[i]=front(t,1);ys[i].b->v[ys[i].o]=i;}rb=0;for(I i=0;i<M;i++)rb+=bwalk(ys[i]);for(I i=0;i<M;i++)bdrop(ys[i],1);bdrop(t,1);});}
 T("queens 9, tails shared",0,{rc=cq(0,9,9);},{rb=bq(NIL,9,9);});
 T("map 100k into a new list, x100",0,{rc=0;for(int i=0;i<100;i++){C1*x=cmap(c);rc+=x->v[0];cdrop1(x);}},{rb=0;for(int i=0;i<100;i++){L x=bmap(b);rb+=x.b->v[x.o];bdrop(x,1);}});
 T("filter 100k, size unknown, x100",0,{rc=0;for(int i=0;i<100;i++){C1*x=cfil(c);rc+=cwalk(x);cdrop1(x);}},{rb=0;for(int i=0;i<100;i++){L x=bfil(b);rb+=bwalk(x);bdrop(x,1);}});
 {C1*c3=cbuild(3);L b3=bbuild(3);T("map a list of 3, 5M times",0,{rc=0;for(int i=0;i<5000000;i++){C1*x=cmap(c3);rc+=x->v[0];cdrop1(x);}},{rb=0;for(int i=0;i<5000000;i++){L x=bmap(b3);rb+=x.b->v[x.o];bdrop(x,1);}});
 T("filter a list of 3, 5M times",0,{rc=0;for(int i=0;i<5000000;i++){C1*x=cfil(c3);rc+=cwalk(x);cdrop1(x);}},{rb=0;for(int i=0;i<5000000;i++){L x=bfil(b3);rb+=bwalk(x);bdrop(x,1);}});}
 {double t=now();for(int i=0;i<10;i++){L x=bpush(1000000);bdrop(x,1);}printf("push 1M at the end: blocks %.2f ms\n",(now()-t)/10);}
 {double t=now();I s=0,x=1;for(int i=0;i<1000;i++){x=(x*7919+13)%100000;C1*p=c;for(I k=0;k<x;k++)p=p->t;s+=p->v[0];}double tc=(now()-t)*1e3;t=now();I u=0;x=1;for(int i=0;i<10000000;i++){x=(x*7919+13)%100000;u+=b.b->v[b.o+x];}double tb=(now()-t)/10;printf("read by index in 100k, each: cells %.0f ns, blocks %.1f ns (%ld)\n",tc,tb,(s^u)&1);}
}
