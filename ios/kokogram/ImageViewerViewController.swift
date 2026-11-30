import UIKit

final class ImageViewerViewController: UIViewController {
    private let image: UIImage

    init(image: UIImage) {
        self.image = image
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .fullScreen
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        let imageView = UIImageView(image: image)
        imageView.contentMode = .scaleAspectFit
        imageView.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(imageView)
        let close = UIButton(type: .system)
        close.setTitle("close", for: .normal)
        close.addTarget(self, action: #selector(closeTapped), for: .touchUpInside)
        close.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(close)
        let save = UIButton(type: .system)
        save.setTitle("save to Photos", for: .normal)
        save.addTarget(self, action: #selector(saveTapped), for: .touchUpInside)
        save.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(save)
        NSLayoutConstraint.activate([
            imageView.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 12),
            imageView.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -12),
            imageView.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 44),
            imageView.bottomAnchor.constraint(equalTo: save.topAnchor, constant: -20),
            close.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 8),
            close.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            save.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            save.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -12),
        ])
    }

    @objc private func closeTapped() { dismiss(animated: Theme.shouldAnimate) }

    @objc private func saveTapped() {
        UIImageWriteToSavedPhotosAlbum(image, nil, nil, nil)
        let a = UIAlertController(title: "saved", message: "The image is now in Photos.", preferredStyle: .alert)
        a.addAction(UIAlertAction(title: "ok", style: .default))
        present(a, animated: Theme.shouldAnimate)
    }
}
