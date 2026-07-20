import { LoaderCircle } from "lucide-react";

type TaskRunningBannerProps = {
  message: string;
  detail?: string;
};

export function TaskRunningBanner({ message, detail }: TaskRunningBannerProps) {
  return (
    <div className="task-running-banner" role="status">
      <LoaderCircle size={17} className="spin" />
      <div>
        <strong>{message}</strong>
        {detail && <span>{detail}</span>}
      </div>
    </div>
  );
}
