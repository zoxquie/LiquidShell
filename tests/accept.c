/* Black-box acceptance checks. Start the app (after first-run setup), then run this
   on the same desktop:  accept.exe C:\path\to\LiquidShell.exe
   Prints PASS/FAIL per line; exit code = number of failures. */
#define UNICODE
#include <windows.h>
#include <tlhelp32.h>
#include <psapi.h>
#include <stdio.h>
#ifndef ID
#define ID L"LiquidShell"
#endif
#define WM_TRAY (WM_APP+1)
#define WM_CMD (WM_APP+2)
static int fails; static FILE *out; static DWORD pid; static HWND hub;
static void check(int ok,const char*n){fprintf(out,"%s  %s\n",ok?"PASS":"FAIL",n);fflush(out);if(!ok)fails++;}
typedef struct{int visible,button,settings,settingsVisible,layeredPanels;HWND set,menu;}W;
static BOOL CALLBACK each(HWND h,LPARAM l){W*w=(W*)l;DWORD p;GetWindowThreadProcessId(h,&p);if(p!=pid)return TRUE;WCHAR c[128],t[128];GetClassNameW(h,c,128);GetWindowTextW(h,t,128);
 if(wcscmp(c,ID L".Window")&&wcscmp(c,ID L".Hub"))return TRUE; LONG ex=GetWindowLongW(h,GWL_EXSTYLE);int v=IsWindowVisible(h);
 if(v){w->visible++; if((ex&WS_EX_APPWINDOW)||(!(ex&WS_EX_TOOLWINDOW)&&!GetWindow(h,GW_OWNER)))w->button++;}
 if(!wcscmp(t,ID L" Settings")){w->settings++;w->set=h;if(v)w->settingsVisible++;} if(ex&WS_EX_TRANSPARENT)w->layeredPanels++; if(!wcscmp(c,ID L".Window")&&!(ex&WS_EX_TRANSPARENT)&&!wcscmp(t,ID)&&v)w->menu=h; return TRUE;}
static W look(void){W w={0};EnumWindows(each,(LPARAM)&w);return w;}
static int procs(const WCHAR*exe){int n=0;HANDLE s=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);PROCESSENTRY32W e={sizeof e};if(Process32FirstW(s,&e))do{if(!lstrcmpiW(e.szExeFile,exe))n++;}while(Process32NextW(s,&e));CloseHandle(s);return n;}
static void launch(const WCHAR*exe,const WCHAR*a){WCHAR c[1024];swprintf(c,1024,L"\"%ls\" %ls",exe,a);STARTUPINFOW si={sizeof si};PROCESS_INFORMATION pi;if(CreateProcessW(NULL,c,NULL,NULL,FALSE,0,NULL,NULL,&si,&pi)){WaitForSingleObject(pi.hProcess,8000);CloseHandle(pi.hProcess);CloseHandle(pi.hThread);}Sleep(1200);}
static double cpu(HANDLE h){FILETIME c,e,k,u;GetProcessTimes(h,&c,&e,&k,&u);ULARGE_INTEGER a={{k.dwLowDateTime,k.dwHighDateTime}},b={{u.dwLowDateTime,u.dwHighDateTime}};return(a.QuadPart+b.QuadPart)/1e7;}
int wmain(int n,WCHAR**v){
 if(n<2)return 99; out=n>2?_wfopen(v[2],L"w"):stdout; const WCHAR*exe=v[1],*base=wcsrchr(exe,'\\');base=base?base+1:exe;
 hub=FindWindowW(ID L".Hub",NULL);check(hub!=NULL,"app is running");if(!hub)return 1;GetWindowThreadProcessId(hub,&pid);W w=look();
 check(procs(base)==1,"exactly one process");check(w.settingsVisible==0,"starts in the background with no Settings window");check(w.button==0,"no taskbar button while in the background");
 SetProcessDPIAware(); SetForegroundWindow(hub);
 launch(exe,L"");w=look();check(w.settingsVisible==1&&w.settings==1,"launching again opens the one Settings window");check(procs(base)==1,"second copy hands over and leaves");check(w.button==0,"no taskbar button or Alt+Tab entry with Settings open");HWND s=w.set;
 launch(exe,L"");launch(exe,L"--settings");w=look();check(w.settings==1&&w.set==s,"more launches reuse the same window");
 PostMessageW(s,WM_CLOSE,0,0);Sleep(700);check(IsWindow(s)&&!IsWindowVisible(s),"Close hides the window");check(IsWindow(hub),"app keeps running after Close");
 PostMessageW(hub,WM_TRAY,0,MAKELPARAM(NIN_SELECT,1));Sleep(900);check(IsWindowVisible(s),"clicking the tray icon opens Settings");
 PostMessageW(s,WM_SYSCOMMAND,SC_MINIMIZE,0);Sleep(700);check(!IsWindowVisible(s)&&!IsIconic(s),"Minimize hides to the tray");
 PostMessageW(hub,WM_HOTKEY,1,0);Sleep(900);check(IsWindowVisible(s),"the global shortcut opens Settings");PostMessageW(s,WM_CLOSE,0,0);Sleep(500);
 PostMessageW(hub,WM_TRAY,MAKEWPARAM(900,700),MAKELPARAM(WM_CONTEXTMENU,1));Sleep(1000);w=look();check(w.menu!=NULL,"right-clicking the tray icon opens the menu");check(w.button==0,"no taskbar button with the menu open");if(w.menu){PostMessageW(w.menu,WM_KEYDOWN,VK_ESCAPE,0);Sleep(500);check(!IsWindowVisible(w.menu),"Escape closes the menu");}
 int before=look().layeredPanels;SendMessageW(hub,WM_CMD,4,0);Sleep(900);int off=look().layeredPanels;SendMessageW(hub,WM_CMD,4,0);Sleep(900);check(off==0&&look().layeredPanels==before,"pause removes the taskbar glass and resume brings it back");
 UINT tc=RegisterWindowMessageW(L"TaskbarCreated");PostMessageW(hub,tc,0,0);Sleep(2500);check(IsWindow(hub)&&look().button==0,"survives an Explorer restart notice");
 HANDLE p=OpenProcess(PROCESS_QUERY_INFORMATION|PROCESS_VM_READ|SYNCHRONIZE,FALSE,pid);Sleep(3000);double a=cpu(p);DWORD t=GetTickCount();Sleep(20000);double d=(cpu(p)-a)/((GetTickCount()-t)/1000.0);SYSTEM_INFO si;GetSystemInfo(&si);PROCESS_MEMORY_COUNTERS_EX m={0};m.cb=sizeof m;GetProcessMemoryInfo(p,(void*)&m,sizeof m);
 fprintf(out,"INFO  idle CPU %.3f%% of one core, %.3f%% of the PC; private memory %.1f MB; working set %.1f MB\n",d*100,d*100/si.dwNumberOfProcessors,m.PrivateUsage/1048576.0,m.WorkingSetSize/1048576.0);check(d*100/si.dwNumberOfProcessors<0.5,"idle CPU under 0.5% of the PC");
 if(n>3){launch(exe,L"--exit");check(WaitForSingleObject(p,8000)==WAIT_OBJECT_0,"Exit ends the process");check(FindWindowW(ID L".Hub",NULL)==NULL,"nothing left behind after Exit");}
 fprintf(out,"%d failure(s)\n",fails);fclose(out);return fails;}
