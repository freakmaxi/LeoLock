// Standalone mGBA test fixture. No BIOS calls, ROM assets or save hardware.
typedef unsigned short pixel;
#define REG(a) (*(volatile pixel *)(a))
#define RGB(r,g,b) ((r) | ((g)<<5) | ((b)<<10))
#define WHITE RGB(30,31,31)
#define TEAL RGB(5,28,23)
#define NAVY RGB(2,4,8)
#define GOLD RGB(31,21,5)
static void rect(int x,int y,int w,int h,pixel color) {
    volatile pixel *v=(volatile pixel *)0x6000000;
    for(int j=y;j<y+h;j++) for(int i=x;i<x+w;i++) v[j*240+i]=color;
}
static void label(int x,int y,const char *s,int scale,pixel color) {
    static const unsigned short glyph[91]={
        ['0']=075557,['1']=026227,['2']=071747,['3']=071717,['4']=055711,
        ['5']=074717,['6']=074757,['7']=071111,['8']=075757,['9']=075717,
        ['A']=025755,['B']=065656,['C']=074447,['D']=065556,['E']=074647,['F']=074644,
        ['I']=072227,['K']=055655,['L']=044447,['M']=057555,['N']=057775,
        ['O']=075557,['R']=065655,['S']=074717,['T']=072222,['U']=055557,
        ['V']=055552,['W']=055575,['Y']=055222,[':']=002020
    };
    for(;*s;s++,x+=4*scale) for(int i=0;i<15;i++)
        if(glyph[(unsigned)*s] & (1<<(14-i))) rect(x+i%3*scale,y+i/3*scale,scale,scale,color);
}
void run(void){
    REG(0x4000000)=0x403;
    rect(0,0,240,160,NAVY);
#ifdef QUOTA_TITLE
    label(10,16,QUOTA_TITLE,4,TEAL);
#else
    label(26,16,"LEOLOCK TEST",4,TEAL);
#endif
    // Clock timer 0 at 16,384 Hz, independently of rendering cost.
    REG(0x4000100)=0;
    REG(0x4000102)=0x83;
    unsigned previous=0,ticks=0,last=~0u,mark=0,down=0;
    for(;;){
        while(REG(0x4000006)>=160){}
        while(REG(0x4000006)<160){}
        unsigned now=REG(0x4000100);
        ticks+=(now-previous)&0xffff;
        previous=now;
        unsigned sec=ticks>>14;
        if(sec!=last){
            last=sec;
            char clock[]="0:00";
            unsigned m=sec/60,r=sec-m*60;
            clock[0]+=m%10; clock[2]+=r/10;clock[3]+=r%10;
            rect(0,47,240,57,NAVY);
            label(51,48,clock,9,WHITE);
#ifdef QUOTA_TITLE
            label(44,110,"A TO MARK",4,TEAL);
#else
            rect(20,101,sec<180?sec*10/9:200,3,sec<120?TEAL:GOLD);
            rect(0,110,240,21,NAVY);
            if(sec>=180) label(44,110,"SAVE CHECK",4,GOLD);
            else if(sec>=120) label(42,110,"1 MIN LEFT",4,GOLD);
            else label(44,110,"A TO MARK",4,TEAL);
#endif
        }
        unsigned press=!(REG(0x4000130)&1);
        if(press&&!down){
            mark=(mark+1)%10;
            char text[]="MARK 0";text[5]+=mark;
            rect(82,137,80,18,NAVY);label(86,137,text,3,WHITE);
        }
        down=press;

    }
}
