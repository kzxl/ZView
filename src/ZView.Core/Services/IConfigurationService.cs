using ZView.Core.Models;

namespace ZView.Core.Services
{
    public interface IConfigurationService
    {
        ViewerConfiguration Load();
        void Save(ViewerConfiguration configuration);
    }
}
