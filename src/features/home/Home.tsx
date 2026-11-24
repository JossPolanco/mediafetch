import { Sparkles } from "lucide-react";

export default function Home() {
  return (
    <div className="min-h-screen bg-base-100 text-base-content p-6 flex items-center justify-center select-none">
      <div className="bg-base-200 rounded-3xl p-8 max-w-md w-full border border-base-300/80 shadow-sm text-center space-y-4">
        <div className="w-16 h-16 rounded-2xl bg-primary/10 text-primary flex items-center justify-center mx-auto">
          <Sparkles className="w-8 h-8 text-primary" />
        </div>
        <h1 className="text-3xl font-black tracking-tight text-base-content">
          Hello World!
        </h1>
        <p className="text-sm opacity-60">Youtube Downloader</p>
      </div>
    </div>
  );
}
